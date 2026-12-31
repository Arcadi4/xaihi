"""Exercise the player-facing compiler with fabricated input tables, never the network."""
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from source import bindings, gear_catalog, roster
from xaip import write_bundle

ROOT = Path(__file__).resolve().parents[2]
EXE = Path(os.getenv("XAIHI_TEST_BIN", ROOT / "target/release/xaihi")).resolve()
HEAD = "team 甲 乙 丙 丁\nperiod 10s\n"
BODY = "0f 甲/战技:mark 挂印记\n+0.05s 乙/连携\n? 丙/连携 等受击\n"


def tables():
    growth = {}
    for name in "甲乙丙丁":
        tag = "<#ba.new>新印记</>"
        event = f"有敌人进入{tag}状态时" if name == "乙" else "主控干员受到攻击后"
        def group(kind, ids, description):
            return dict(name=dict(text="示例"), desc=dict(text=description),
                        skillGroupType=kind, skillIdList=ids)
        skills = dict(battle=group(1, [name+"_mark", name+"_other"], f"造成<@ba.pd>物理伤害</>并{tag}。"),
                      combo=group(3, [name+"_combo"], event+"可以发动。"))
        growth[name] = dict(name=dict(text=name), rarity=5, charTypeId="新元素",
                            profession=1, weaponType=2, skillGroupMap=skills)

    def patch(skill, level, desc):
        return dict(skillId=skill, level=level, description=dict(text=desc),
                    skillName=dict(text="属性"), blackboard=[dict(key="n", value=level)])
    gear = dict(ItemTable={k:dict(name=dict(text=k)) for k in ["剑","盾","衣","袖","环","剧情"]},
                I18nTextTable_CN={},
                WeaponBasicTable={"剑":dict(weaponType=2, weaponSkillList=["w"]),
                                  "盾":dict(weaponType=7), "剧情":dict(isStoryWeapon=True)},
                EquipTable={k:dict(suitID="new", partType=i, minWearLv=30)
                            for i,k in enumerate(["衣","袖","环"])},
                EquipSuitTable={"new":dict(list=[dict(suitName=dict(text="新套"), equipCnt=3,
                                                        skillID="s", skillLv=1)])},
                SkillPatchTable=dict(w=dict(SkillPatchDataBundle=[patch("w", n, "属性+{n}") for n in [1,2]]),
                                     s=dict(SkillPatchDataBundle=[patch("s",1,"受击后触发")])))
    growth["甲"]["skillGroupMap"]["attack"] = group(0, ["段1","段2","段3"], "普攻")
    growth["乙"]["skillGroupMap"]["attack"] = group(0, ["乙1"], "普攻")
    return dict(CharGrowthTable=growth, **gear)


def inputs():
    gear = tables()
    rows = roster(gear["CharGrowthTable"], {})
    basic = next(s for s in rows["甲"]["skills"] if s["type"] == 0)
    basic["basicSequence"] = dict(sharedRevision="r", steps=[
        dict(id="段1", offset=0), dict(id="段2", offset=12), dict(id="段3", offset=31)])
    return rows, gear_catalog(gear)


class PassiveTests(unittest.TestCase):
    def test_only_known_display_expressions(self):
        row = dict(blackboard=[dict(key="rate",value=.75),dict(key="count",value=3)])
        tokens = "{1-rate:0%} {rate*count:0.0%} {count} {rate :0.0%} {unknown} {rate/2:0}"
        self.assertEqual(bindings(tokens,[row],bare=True),{"{1-rate:0%}":"25%",
            "{rate*count:0.0%}":"225.0%","{count}":"3","{rate :0.0%}":"75.0%"})
        row["blackboard"].append(dict(key="rate",value=.25))
        self.assertEqual(bindings(tokens,[row],bare=True),{"{count}":"3"})


@unittest.skipUnless(EXE.is_file(), "build xaihi first")
class CompilerTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cwd = Path(tmp.name)
        self.bundle = self.cwd / "demo.xaip"
        actors, gear = inputs()
        write_bundle(self.bundle,dict(version="test",sharedRevision="r",profile=dict(rank=9)),
                     dict(gear=gear),actors,[])
        (self.cwd/"roster.json").write_text(json.dumps(dict(version="test",rank=9,
                                                operators=actors,gear=list(gear.values()))))

    def call(self, *args, source="", failure=None, cached=False):
        command = [EXE, *args, *(["--cache", self.cwd] if cached else ["--bundle",self.bundle])]
        p = subprocess.run(command, input=source, cwd=self.cwd, text=True, capture_output=True,
                           env=None if cached else {"PATH":""})
        if failure:
            self.assertNotEqual(p.returncode,0)
            self.assertIn(failure,p.stderr)
            return
        self.assertEqual(p.returncode,0,p.stderr)
        return json.loads(p.stdout)

    def test_doctor_without_backend(self):
        info = self.call("doctor")
        self.assertEqual(info["catalog"]["operators"],4)
        self.assertFalse(info["simulated"])
        self.assertFalse(info["replayFiles"]["kernel"])
        self.assertFalse(info["replayFiles"]["bun"])

    def test_combo_priority_does_not_change_main_or_slots(self):
        order = "乙 甲 丁 丙"
        code = HEAD+"combo-priority "+order+"\n"+BODY
        plan = self.call("compile","-","--emit","-",source=code)
        self.assertEqual(plan["team"],list("甲乙丙丁"))
        self.assertEqual(plan["sheet"]["combo_priority"],order.split())
        self.assertEqual(plan["sheet"]["main_slot"],1)
        self.call("compile","-","--emit","plan.html",source=code)
        self.assertIn("乙 → 甲 → 丁 → 丙",(self.cwd/"plan.html").read_text())
        for bad in ["乙 甲 丁", "乙 甲 丁 丁", "乙 甲 丁 戊", order+"\ncombo-priority "+order]:
            self.call("compile","-",source=code.replace(order,bad),failure="E_PRIORITY")

    def test_compile_and_map_source(self):
        code = HEAD+"expect min-combos=1 no-sp-loss\n# 注释\n"+BODY
        obj = self.call("compile","-","--emit","-",source=code)
        self.assertEqual(obj,self.call("compile","-","--emit","-",source=code,cached=True))
        self.assertFalse(obj["simulated"])
        self.assertEqual(obj["period"],300)
        self.assertEqual(obj["expectLine"],3)
        self.assertEqual(obj["expect"],["--min-combos=1","--no-sp-loss"])
        self.assertEqual([s["frame"] for s in obj["steps"]],[0,2,None])
        self.assertEqual(obj["steps"][1]["conditions"][0]["alternatives"][0]["triggerLines"],[5])
        first,second,last = obj["sheet"]["steps"]
        self.assertEqual(first["instruction"],"挂印记")
        self.assertEqual(first["skill_id"],"甲_mark")
        self.assertEqual(second["source_line"],6)
        self.assertTrue(last["situational"])
        self.assertNotIn("at_seconds",last)

    def test_source_errors_never_emit_sheet(self):
        dest = self.cwd/"bad.json"
        for code,problem in [
            ("team 甲 乙 甲 丁\n","1: E_TEAM"),(HEAD+"expect --report=x\n"+BODY,"3: E_EXPECT"),
            (HEAD+"+1f 甲/战技","3: E_TIME"),(HEAD+"NaNs 甲/战技","3: E_TIME"),
            (HEAD+"10s 甲/战技","3: E_PERIOD"),(HEAD+"10f 乙/战技\n9f 甲/战技","4: E_ORDER"),
            (HEAD+"1f 甲/战技\n+0f 甲/连携","4: E_COLLISION"),(HEAD+BODY+"3f 甲/战技","6: E_ORDER"),
            (HEAD+"0f 乙/战技:甲_mark","3: E_BRANCH"),(HEAD+"0f 乙/战技:","3: E_BRANCH"),
            (HEAD+"0f 戊/战技","3: E_ACTION"),(HEAD+"? 甲/战技","4: E_TIME"),
            (HEAD+"gear 甲/盾/-/-/-/-\n"+BODY,"3: E_GEAR")]:
            with self.subTest(code=code):
                self.call("compile","-","--emit",dest,source=code,failure=problem)
                self.assertFalse(dest.exists())

    def test_anchored_time_and_bursts_interleave(self):
        code = HEAD+"起手: 0f 甲/普攻 x3\n6f 乙/战技\n起手+32f 甲/战技\n"
        plan = self.call("compile","-","--emit","-",source=code)
        self.assertEqual(plan,self.call("compile","-","--emit","-",source=code,cached=True))
        self.assertEqual([s["frame"] for s in plan["steps"]],[0,6,12,31,32])
        self.assertEqual([s.get("skillId") for s in plan["steps"] if s.get("segment")],
                         ["段1","段2","段3"])
        self.assertEqual(plan["sheet"]["steps"][3]["segment"],3)
        moved = self.call("compile","-",source=code.replace("起手+32f","+32f"))
        self.assertEqual(moved["steps"][-1]["frame"],38)
        self.assertIn("W_RELATIVE",[w["code"] for w in moved["warnings"]])
        burst = self.call("compile","-",source=HEAD+"0f 甲/普攻 x3\n+1f 甲/战技")
        self.assertEqual(burst["steps"][-1]["frame"],32)

    def test_blocks_keep_event_references_and_source_lines(self):
        code = ("team 甲 乙 丙 丁\ngear 甲\n  环\n  衣\n  剑\n  袖\n"
                "expect\n  combos >= 2\n  inputs <= 2\n  sp_delta >= -1.5\n"
                "rotation 10s\n  0f 甲/战技\n  开窗: when 乙/连携.ready +2f..0.2s\n"
                "    乙/连携\n  after 开窗.hit +1f\n    甲/战技\n  ? 丙/连携")
        plan = self.call("compile","-","--emit","-",source=code)
        self.assertTrue(plan["gear"][0]["build"]["sets"][0]["thresholdMet"])
        self.assertEqual(plan["pendingEvents"],2)
        self.assertFalse(plan["simulated"])
        self.assertEqual(plan["expect"],["--min-combos=2","--max-inputs=2","--min-sp-delta=-1.5"])
        self.assertEqual([w["line"] for w in plan["warnings"] if w["code"]=="W_EXPECT"],[8,9])
        _, ready, hit, optional = plan["steps"]
        self.assertIsNone(ready["frame"])
        self.assertEqual(ready["wait"],dict(line=13,event="ready",delay=2,maxDelay=6))
        self.assertEqual(hit["wait"]["fromLine"],14)
        self.assertNotIn("wait",optional)
        self.call("compile","-","--emit","early.json",source=code,failure="E_PENDING")
        self.assertFalse((self.cwd/"early.json").exists())

    def test_ambiguous_or_unsupported_programs(self):
        for text, error in [
            ("gear 甲\n  衣\n  衣\n0f 甲/战技","5: E_GEAR"),
            ("gear 甲\n  盾\n0f 甲/战技","4: E_GEAR"),
            ("expect\n  sp_delta >= NaN\n0f 甲/战技","4: E_EXPECT"),
            ("a+1f 甲/战技","E_ANCHOR"), ("a: 0f 甲/战技\na: 1f 乙/战技","E_ANCHOR"),
            ("0f 甲/普攻 x3\n12f 甲/战技","E_COLLISION"), ("280f 甲/普攻 x3","E_PERIOD"),
            ("0f 乙/普攻 x2","E_CHAIN"), ("0f 甲/普攻 x4","E_CHAIN"),
            ("0f 甲/战技 x2","E_CHAIN"), ("0f 甲/普攻 x-2","E_CHAIN"),
            ("0f 甲/普攻 x2 x2","E_SYNTAX"), ("0f 甲/战技 if(ready)","E_SYNTAX"),
            ("0f 甲/战技\nwhen 甲/连携.ready +1f\n  乙/连携","E_EVENT"),
            ("0f 甲/战技\nafter 乙/战技.hit\n  乙/连携","E_EVENT"),
            ("0f 甲/战技\nafter 甲/战技.hit +5f..4f\n  乙/连携","E_TIME"),
            ("0f 甲/战技\nafter 甲/战技.hit\n  乙/连携\n  丙/连携","E_BLOCK"),
            ("0f 甲/战技\nafter 甲/战技.hit\n  乙/连携\n+1f 甲/战技","E_TIME"),
            ("0f 甲/战技\n1f 甲/战技\nafter 甲/战技.hit\n  乙/连携","E_EVENT")]:
            with self.subTest(text=text):
                self.call("compile","-",source=HEAD+text,failure=error)

    def test_auto_gear_remains_a_draft_until_replayed(self):
        code = HEAD+"gear 甲\n  剑\n  auto\ngear 乙 auto\noptimize damage\n"+BODY
        plan = self.call("compile","-","--emit","-",source=code)
        self.assertEqual(plan["equipment"],dict(complete=False,filled=1,pending=9,total=20))
        self.assertEqual(plan["optimize"],"damage")
        self.assertEqual(plan["gear"][0]["empty"],["护甲","护手","配件Ⅰ","配件Ⅱ"])
        self.assertEqual([g["auto"] for g in plan["gear"]],[True,True])
        self.assertEqual(plan["unassigned"],["丙","丁"])
        self.assertEqual(plan,self.call("compile","-","--emit","-",source=code,cached=True))
        self.assertEqual(plan["sheet"]["members"][0]["loadout"][0]["id"],"剑")
        self.assertTrue(plan["gearPool"])
        self.call("compile","-","--emit","draft.json",source=code,failure="E_PENDING")
        self.assertFalse((self.cwd/"draft.json").exists())
        for invalid, err in [("gear 甲\n  auto\n  auto","E_GEAR"),("gear 甲 foo","E_GEAR"),
                             ("gear 甲 auto\ngear 甲 auto","E_GEAR"),("optimize gold","E_OPTIMIZE"),
                             ("optimize period period","E_OPTIMIZE"),
                             ("optimize damage\noptimize damage","E_OPTIMIZE")]:
            self.call("compile","-",source=HEAD+invalid+"\n"+BODY,failure=err)

    def test_same_frame_is_not_an_earlier_source(self):
        code = HEAD+BODY.replace("+0.05s","0f")
        obj = self.call("compile","-",source=code)
        self.assertEqual(obj["steps"][1]["conditions"][0]["alternatives"][0]["triggerLines"],[])
        self.assertEqual(obj["warnings"][0]["code"],"W_COMBO")
        self.assertEqual(obj["warnings"][0]["line"],4)

    def test_per_wearer_and_rank(self):
        args = ["data","gear","剑","衣","--rank","2"]
        detail = self.call(*args)
        self.assertEqual(detail,self.call(*args,cached=True))
        self.assertEqual(detail["items"][0]["skills"][0]["effect"]["text"],"属性+2")
        self.assertFalse(self.call("data","gear","剑","--rank","3")["items"][0]["skills"][0]["resolved"])
        self.call("data","gear","剧情",failure="未知装备")
        code = HEAD+"gear 甲/剑/衣/袖/环/-\ngear 乙/-/衣/袖/-/-\n"+BODY
        data = self.call("compile","-",source=code)
        self.assertEqual(data,self.call("compile","-",source=code,cached=True))
        self.assertEqual([row["build"]["sets"][0]["thresholdMet"] for row in data["gear"]],[True,False])

    def test_owned_and_protect_existing_outputs(self):
        path = self.cwd/".xaihi/owned.txt"
        path.parent.mkdir()
        path.write_text("甲\n乙\n丙\n")
        code = HEAD+BODY
        self.call("compile","-","--owned",source=code,failure="E_OWNED")
        self.call("compile","-","--emit","team.json",source=code)
        original = (self.cwd/"team.json").read_bytes()
        self.call("compile","-","--emit","team.json",source=code.replace("0f","1f"),failure="team.json")
        self.assertEqual((self.cwd/"team.json").read_bytes(),original)
        self.assertEqual(path.read_text(),"甲\n乙\n丙\n")


@unittest.skipUnless(os.getenv("XAIHI_ENDAXIS") and os.getenv("XAIHI_TEST_BUNDLE"),
                     "requires an explicit trusted Endaxis checkout and local XAIP")
class RotationReplayTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cwd = Path(tmp.name)

    def replay(self, source, status, *extra, cycles=3):
        path = self.cwd/"plan.axis"
        path.write_text(source)
        args = ["bun","--no-install",ROOT/"tools/endaxis/run.mjs",path,
                "--source",os.environ["XAIHI_ENDAXIS"],"--cli",EXE,
                "--bundle",os.environ["XAIHI_TEST_BUNDLE"],"--hp","10000000",
                "--cycles",str(cycles),*extra]
        result = subprocess.run(args,text=True,capture_output=True)
        self.assertEqual(result.returncode,status,result.stderr or result.stdout[:700])
        if "--human" in extra:
            return result.stdout
        return result.stderr if status == 1 else json.loads(result.stdout)

    def test_brief_leads_with_failure_or_requested_action(self):
        src = (ROOT/"fixtures/rotation/priority.axis").read_text()
        trace = self.replay(src,0,"--human","--trace","2:32",cycles=2)
        self.assertIn("追踪 第2轮 L32",trace.splitlines()[1])
        self.assertEqual(trace.count("实际伤害"),6)
        self.assertEqual(trace.count("← 第1轮 L46"),3)
        self.assertIn("读取 count → conductCnt=3",trace)
        self.assertIn("final_rate=6",trace)
        self.assertNotIn("窗口已用/开启",trace)
        failed = self.replay(src.replace("1837f","1800f"),2,"--human",cycles=2)
        self.assertTrue(failed.splitlines()[1].startswith("首错 "))
        self.assertEqual(failed.count("缺 1.67"),1)

    def test_automatic_continuations_keep_relative_and_absolute_times(self):
        sheet = self.cwd/"steps.json"
        code = """team 余烬 管理员 弧光 佩丽卡
period 300f
0f 余烬/普攻 x4
下一步: +45f 管理员/战技
下一步+45f 弧光/战技
260f 余烬/普攻 x1
"""
        kits = "".join(f"\ngear {name} auto" for name in ["余烬","管理员","弧光","佩丽卡"])
        result = self.replay(code+kits,0,"--sheet",sheet,"--candidates","1",cycles=1)
        self.assertEqual(result["adjustments"],[{"line":3,"segment":4,"from":102,"boundary":102,"frame":103}])
        steps = json.loads(sheet.read_bytes())["steps"]
        self.assertEqual([round(s["at_seconds"]*30) for s in steps],[0,31,60,103,148,193,260])
        alias = "team 管理员 余烬 弧光 佩丽卡\nperiod 300f\n0f 管理员/普攻 x5"
        self.assertEqual(self.replay(alias+kits,0,"--candidates","1",cycles=1)["review"]["started"],5)
        fixed = code.split("下一步")[0].replace("0f 余烬/普攻 x4", "\n".join(
            f"{f}f 余烬/普攻:attack{i}" for i,f in enumerate([0,31,60,102],1)))
        problem = self.replay(fixed+kits,2,"--candidates","1",cycles=1)
        self.assertEqual(problem["adjustments"],[])
        self.assertEqual(problem["review"]["firstProblem"]["frame"],102)

    def test_event_search_and_uninterrupted_replay(self):
        report, sheet, project = [self.cwd/f"{name}.json" for name in ("report","sheet","project")]
        code = (ROOT/"fixtures/rotation/tactics.axis").read_text()
        missing = "team 米米诺 黎风 管理员 余烬\nperiod 905f\n0f 黎风/战技\nwhen 米米诺/连携.ready +10f\n  米米诺/连携"
        missing += "".join(f"\ngear {name} auto" for name in ["米米诺","黎风","管理员","余烬"])
        self.assertIn("4: E_EVENT",self.replay(missing,1,"--sheet",sheet,"--candidates","1"))
        self.assertFalse(sheet.exists())
        good = self.replay(code,0,"--report",report,"--sheet",sheet,"--project",project,cycles=18)
        self.assertEqual(good["review"]["started"],270)
        self.assertEqual(good["review"]["combos"],36)
        self.assertEqual(good["search"]["tried"],2)
        self.assertEqual([(e["rule"],e["matched"],e["total"]) for e in good["events"]],
                         [("when",18,18),("after",18,18)])
        self.assertEqual(good["review"]["origin"]["equipment"],"complete")
        self.assertEqual([(b["observed"],b["delay"],b["frame"]) for b in good["bindings"]],
                         [(263,31,294),(313,15,328)])
        raw = json.loads(report.read_bytes())["axis"]
        self.assertEqual([a["ok"] for a in raw["search"]["attempts"]],[False,True])
        self.assertEqual(len(raw["checks"]),36)
        self.assertTrue(all(c["matched"] for c in raw["checks"]))
        self.assertFalse(any("wait" in s for s in json.loads(sheet.read_bytes())["steps"]))
        self.assertEqual(len(json.loads(project.read_bytes())["scenarios"]),1)
        early = code.replace("+30f..33f","+10f")
        self.assertTrue(self.replay(early,0,cycles=3)["ok"])
        bad = self.replay(early,2,cycles=18)["review"]["firstProblem"]
        self.assertEqual((bad["frame"],bad["actualOperation"]),(6060,"finisher"))
        self.assertEqual((bad["source"]["round"],bad["source"]["segment"]),(7,1))
        self.assertIn("21s",code.splitlines()[bad["source"]["line"]-1])
        strict = self.replay(code.replace("sp_delta >= 0","sp_delta >= 1000"),2,cycles=1)
        self.assertIsNone(strict["search"]["winner"])
        self.assertIn("sp_delta",code.splitlines()[strict["failedExpectationLine"]-1])

    def test_rank_only_passing_variants_and_replay_winner(self):
        src = (ROOT/"fixtures/rotation/mimino.axis").read_text() + "\noptimize combo_rate skill_rate dps"
        other, lock = self.cwd/"other.axis", self.cwd/"fixed.axis"
        other.write_text(src.replace("295f","221f"))
        best = self.replay(src,0,"--compare",other,"--periods","705..1105:200","--lock",lock)
        self.assertEqual(best["search"]["tried"],6)
        self.assertEqual(best["search"]["period"],905)
        self.assertEqual(best["search"]["file"],str(self.cwd/"plan.axis"))
        stats = best["efficiency"]
        self.assertEqual((stats["skills"],stats["combos"]),(9,6))
        self.assertAlmostEqual(stats["scores"]["combo_rate"],360/stats["seconds"])
        self.assertEqual(sum(a["consumed"] for a in stats["actors"]),6)
        self.assertEqual(self.replay(lock.read_text(),0)["efficiency"],stats)
        self.assertIn("128",self.replay(src,1,"--periods","1..129:1"))
        other.write_text(src.replace("min-combos=2","min-combos=1"))
        self.assertIn("--compare",self.replay(src,1,"--compare",other))

    def test_trace_uses_real_condition_calls_and_buff_instances(self):
        src = (ROOT/"fixtures/rotation/frequency.axis").read_text()
        report = self.cwd/"trace.json"
        result = self.replay(src,0,"--trace","2:26","--report",report,cycles=2)
        trace = result["trace"]
        self.assertTrue(trace["receiptsMatched"])
        self.assertEqual(trace["source"]["round"],2)
        opened = [c for c in trace["combos"] if c["window"]]
        self.assertEqual(len({c["actor"] for c in opened}),2)
        self.assertTrue(all(c["passed"] and c["window"]["opened"] == 1837+234 for c in opened))
        self.assertTrue(any(not c["passed"] and not c["window"] for c in trace["combos"]))
        axis = json.loads(report.read_bytes())["axis"]
        self.assertEqual(axis["trace"]["combos"],trace["combos"])
        casts = axis["timeline"]["casts"]
        combo, = [c for c in casts if c["round"] == 2 and c["line"] == 28]
        self.assertTrue(combo["accepted"])
        self.assertEqual((combo["input"], combo["start"], combo["hits"]),
                         (1837+249, 1837+249, [1837+273]))
        battle = [c for c in casts if c["line"] == 31]
        self.assertEqual([c["boundary"] for c in battle], [477, 1837+485])
        self.assertEqual([[(w["first"],w["last"]) for w in c["followups"]] for c in battle],
                         [[(478,527)],[(1837+486,1837+487),(1837+507,1837+541)]])
        self.assertEqual(set(battle[0]["followups"][0]["actions"]), {"普攻","战技","处决"})
        self.assertEqual(sum(a["cleared"] for a in result["efficiency"]["actors"]),4)
        swap, = self.replay(src,0,"--trace","1:29",cycles=1)["trace"]["replacements"]
        self.assertNotEqual(swap["before"]["instanceId"],swap["after"]["instanceId"])
        self.assertEqual(swap["before"]["source"]["line"],28)
        consumed = next(b for b in axis["observations"]["consumedBuffs"] if b["frame"] == 446)
        self.assertEqual(consumed["applications"][-1]["source"]["line"],29)
        self.assertEqual(consumed["instanceId"],swap["after"]["instanceId"])
        hit = self.replay(src,0,"--trace","1:31",cycles=1)["trace"]["hits"][0]
        self.assertGreater(hit["actualDamage"],0)
        self.assertEqual(hit["targetId"],consumed["targetId"])
        self.assertAlmostEqual(hit["skillMultiplierPercent"],100*hit["skillMultiplierCalculation"]["result"],places=4)
        failed = self.replay(src.replace("1837f","1800f"),2,cycles=2)["review"]["firstProblem"]
        self.assertEqual(failed["spNeed"],100)
        self.assertAlmostEqual(failed["spCurrent"],98.33,places=2)
        self.assertEqual(failed["lastSpend"]["source"]["line"],18)
        self.assertTrue(failed["spRecovery"]["reconciled"])
        self.assertAlmostEqual(failed["spRecovery"]["total"],8)
        self.assertEqual(failed["spRecovery"]["gains"][0]["source"],"autoRecovery")

    def test_trace_crosses_cast_and_round_boundaries(self):
        src = (ROOT/"fixtures/rotation/priority.axis").read_text()
        report, project, lock = (self.cwd/name for name in ("report.json","plan.json","fixed.axis"))
        result = self.replay(src,0,"--trace","2:32","--report",report,
                             "--project",project,"--lock",lock,cycles=2)
        scene = json.loads(project.read_bytes())["scenarios"][0]
        self.assertEqual(scene["level"]["enemy"]["enemy"]["editable"]["hp"],10000000)
        self.assertEqual(scene["battle"]["comboSkillPriority"],
                         dict(enabled=True,operatorOrder=["track-2","track-1","track-3","track-4"]))
        self.assertEqual(result["efficiency"]["actors"][2]["combos"],8)
        self.assertEqual(result["efficiency"],self.replay(lock.read_text(),0,cycles=2)["efficiency"])
        trace = result["trace"]
        state = trace["lineage"]
        self.assertEqual(state["gaps"],[])
        self.assertEqual([e["source"]["line"] for e in state["history"]],[20,22,29,30,30,32])
        self.assertEqual(state["history"][1]["delta"],1)
        swap, = state["replacements"]
        self.assertEqual(swap["after"]["instanceId"],trace["consumedBuffs"][0]["instanceId"])
        read, = trace["buffReads"]
        self.assertEqual(read["value"],3)
        self.assertTrue(any(c["to"]==read["desiredKey"] and c["value"]==read["value"] and
                            c["subject"]["instanceId"]==swap["after"]["instanceId"] for c in state["copies"]))
        self.assertEqual([h["entity"]["source"]["round"] for h in trace["hits"]],[1,1,1,2,2,2])
        detail = json.loads(report.read_bytes())["axis"]["trace"]
        graphs = detail["lineage"]["graphs"]
        edges = {e["relation"] for g in graphs for e in g["edges"]}
        self.assertTrue({"previousState","consumedBuff","producedBy","ownedBy","modifiedBy"} <= edges)
        for h in detail["hits"]:
            g = next(g for g in graphs if g["sequence"] == h["sequence"])
            self.assertEqual(sorted(m["index"] for m in g["modifiers"]),list(range(len(h["appliedDamageModifiers"]))))

    def test_compile_run_and_locate_failure(self):
        report = self.cwd/"report.json"
        code = (ROOT/"fixtures/rotation/mimino.axis").read_text()
        good = self.replay(code,0,"--report",report)
        self.assertTrue(good["ok"])
        self.assertEqual(good["review"]["combos"],6)
        self.assertEqual(good["review"]["started"],45)
        self.assertEqual(len(good["skippedLines"]),1)
        raw = json.loads(report.read_bytes())
        observed = raw["axis"]["observations"]
        self.assertEqual(len([w for w in observed["windows"] if "consumed" in w]),6)
        self.assertTrue(any(m.get("sourceActionId","").startswith("equipment:")
                            for hit in observed["damage"] for m in hit["modifiers"]))
        bad = self.replay(code.replace("295f","221f"),2)
        first = bad["review"]["firstProblem"]
        self.assertEqual(first["event"],"ComboWindowUnavailableAtStart")
        self.assertEqual(first["frame"],221)
        self.assertIn("295f",code.splitlines()[first["source"]["line"]-1])
        strict = self.replay(code.replace("min-combos=2","min-combos=3"),2)
        self.assertTrue(strict["review"]["executionOk"])
        self.assertIn("expect",code.splitlines()[strict["failedExpectationLine"]-1])

    def test_gear_required_before_battle_and_on_receipt_review(self):
        src = (ROOT/"fixtures/rotation/tactics.axis").read_text()
        sheet, report = self.cwd/"team.json", self.cwd/"receipt.json"
        bad = self.replay(src.replace("  点剑定位信标\n",""),1,"--sheet",sheet)
        self.assertIn("4: E_GEAR 米米诺 缺少配件Ⅱ",bad)
        self.assertFalse(sheet.exists())
        self.assertIn("E_GEAR 黎风",self.replay("\n".join(
            row for row in src.splitlines() if not row.startswith("gear 黎风")),1))
        self.replay(src,0,"--report",report,cycles=1)
        raw = json.loads(report.read_bytes())
        raw["axis"]["builds"][0]["gears"]["accessory2"] = None
        review = json.loads(subprocess.check_output([EXE,"review","endaxis","--report","-"],
                            input=json.dumps(raw), text=True))
        self.assertFalse(review["ok"])
        self.assertTrue(review["executionOk"])
        self.assertEqual(review["violations"][0]["check"],"equipment")

    def test_single_command_damage_selection_and_lock_replay(self):
        src = ROOT/"fixtures/rotation/auto.axis"
        report, lock, sheet = self.cwd/"auto.json", self.cwd/"lock.axis", self.cwd/"team.json"
        args = [EXE,"run","--source",os.environ["XAIHI_ENDAXIS"],"--bundle",os.environ["XAIHI_TEST_BUNDLE"],
                "--hp","10000000","--cycles","1","--candidates","2"]
        result = json.loads(subprocess.check_output([*args,src,"--lock",lock,"--report",report,
                                                    "--sheet",sheet,"--json"],text=True))
        self.assertTrue(result["ok"])
        self.assertEqual(result["equipment"][0]["slots"][0],"明日之星")
        self.assertEqual(result["search"]["tried"],8)
        self.assertEqual(result["search"]["objective"],"damage")
        raw = json.loads(report.read_bytes())["axis"]
        self.assertEqual(len(raw["search"]["teams"]),2)
        self.assertEqual(result["hpLoss"],max(a["hpLoss"] for a in raw["search"]["attempts"] if a["ok"]))
        chosen = raw["search"]["teams"][result["search"]["selected"]-1]
        self.assertEqual(chosen,[r["ids"] for r in result["equipment"]])
        resolved = json.loads(sheet.read_bytes())
        self.assertNotIn("pendingEquipment",resolved)
        self.assertTrue(all(len(m["loadout"])==5 and all(m["loadout"]) for m in resolved["members"]))
        self.assertNotIn("auto",lock.read_text())
        self.assertNotIn("..",lock.read_text())
        rerun = self.replay(lock.read_text(),0,cycles=1)
        self.assertEqual(result["equipment"],rerun["equipment"])
        self.assertEqual(result["hpLoss"],rerun["hpLoss"])
        self.assertEqual([b["frame"] for b in rerun["bindings"]],[b["frame"] for b in result["bindings"]])
        self.assertNotIn("search",rerun)
        trace = subprocess.check_output([*args,lock],text=True)
        for term in ["[PASS]", "5/5","when 米米诺/连携.ready","after 米米诺/连携.hit","1/1"]:
            self.assertIn(term,trace)
        original = lock.read_bytes()
        self.assertIn("新文件",self.replay(src.read_text(),1,"--lock",lock))
        self.assertEqual(original,lock.read_bytes())

    def test_failed_selection_cannot_lock(self):
        lock = self.cwd/"bad.axis"
        src = (ROOT/"fixtures/rotation/auto.axis").read_text().replace("sp_delta >= 0","sp_delta >= 1000")
        bad = self.replay(src,2,"--candidates","1","--lock",lock,cycles=1)
        self.assertIsNone(bad["search"]["selected"])
        self.assertEqual(bad["search"]["passed"],0)
        self.assertFalse(lock.exists())
        self.assertIn("128",self.replay(src,1,"--candidates","129",cycles=1))
