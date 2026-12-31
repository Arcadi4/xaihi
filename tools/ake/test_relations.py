"""All actors, states and IDs in these fixtures are input data."""
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from relations import attack_sequence, attach_timing, relation_rules
from source import roster
from xaip import write_bundle


EXE = Path(os.getenv("XAIHI_TEST_BIN", Path(__file__).resolve().parents[2] / "target/release/xaihi")).resolve()
MARK = "<#ba.example>新印记</>"
HIT = "<@ba.pd>物理伤害</>"
HEAVY = "主控干员对敌人造成重击后可以发动。"


def actor(name, combo, battle=None):
    def group(kind, text):
        return dict(name=dict(text="技能"), desc=dict(text=text),
                    skillGroupType=kind, skillIdList=[name + str(kind)])
    groups = {"combo": group(3, combo)}
    if battle:
        groups["battle"] = group(1, battle)
    return dict(name=dict(text=name), rarity=5, charTypeId="New", profession=0,
                weaponType=1, skillGroupMap=groups)


class SequenceTests(unittest.TestCase):
    def test_action_time_is_not_damage_or_cooldown(self):
        skill = dict(type=0, ids=["a", "b"])
        permit = dict(action="AllowNextSkillAction", start=12, end=17, allowedSkillIdList=["b"])
        events = [permit, dict(action="DamageAction", start=9, end=14)]
        attach_timing({"actor": dict(skills=[skill])},
                      {"a": dict(durationFrame=150, events=events)}.get, "r")
        self.assertEqual(skill["motionById"], {"a": dict(durationFrame=150, events=[permit])})
        self.assertNotIn("nextWindow", skill["basicSequence"]["steps"][0])

    def test_only_unambiguous_overlapping_windows(self):
        def window(target):
            return [dict(action="ComboCacheAction", start=2, end=17,
                         mappingDataList=[dict(cmdType="Attack", skillId=target)]),
                    dict(action="AllowNextSkillAction", start=8, end=21,
                         allowedSkillIdList=[target])]

        assets = {"a":window("b"), "b":window("c"), "c":window("a")}
        seq = attack_sequence(["a","c","b"], assets.get)
        self.assertEqual([(s["id"],s["offset"]) for s in seq],[("a",0),("b",12),("c",24)])
        self.assertEqual(seq[0]["nextWindow"],[8,17])
        self.assertNotIn("nextWindow",seq[-1])
        self.assertEqual(attack_sequence(["missing"], assets.get),[])
        for events in [window("b")*2, window("other"), window("b")[:1],
                       [window("b")[0],dict(window("b")[1],onlyExecuteWhenSourceIsGuard=True)],
                       [window("b")[0],dict(window("b")[1],start=None)],
                       [window("b")[0],dict(window("b")[1],start=17)]]:
            with self.subTest(events=events):
                self.assertEqual(attack_sequence(["a","b"],{"a":events,"b":[]}.get),
                                 [dict(id="a",offset=0)])


class RelationsTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cache = Path(tmp.name)
        self.actors = {
            "new": actor("甲", HEAVY + f"造成{HIT}并施加{MARK}。"),
            "enter": actor("乙", f"当有敌人进入{MARK}状态时可以发动。"),
            "read": actor("丙", f"主控干员对处于{MARK}状态的目标进行重击后可以发动。"),
            "unknown": actor("丁", f"目标身上出现异象。未施加{MARK}。")
        }

    def compile(self):
        return roster(self.actors, {}, rank=9, rules=relation_rules(self.cache, "v", 9))

    def query(self, rows, *flags):
        if not EXE.is_file():
            self.skipTest("build xaihi first")
        bundle = self.cache / "fixture.xaip"
        write_bundle(bundle, dict(version="v", sharedRevision="r", profile=dict(rank=9)), {}, rows, [])
        (self.cache / "roster.json").write_text(json.dumps(dict(version="v", rank=9, operators=rows)))
        args = ["data", "roster", *flags]
        cached = subprocess.check_output([EXE, *args, "--cache", self.cache], text=True)
        native = subprocess.check_output([EXE, "--bundle", bundle, *args], env={"PATH": ""}, text=True)
        self.assertEqual(cached, native)
        return native

    def test_new_operator_distinguishes_enter_from_existing_state(self):
        rows = self.compile()
        self.assertIn("连携候选", self.query(rows, "--include", "甲,乙,丙"))
        self.assertNotIn("连携候选", self.query(rows, "--overview"))
        data = json.loads(self.query(rows, "--links=json"))
        self.assertFalse(data["simulated"])
        a, b, c, d = data["combos"]
        self.assertEqual(a["alternatives"][0]["condition"]["event"], "heavy")
        enter, = b["alternatives"]
        read, = c["alternatives"]
        self.assertEqual(enter["triggers"], read["prerequisites"])
        self.assertEqual(enter["triggers"][0]["source"]["id"], "new")
        self.assertEqual(read["triggers"], [])
        self.assertEqual(d["alternatives"], [])
        self.assertIn("待核对", self.query(rows, "--links", "--include", "丁"))
        self.assertIn("未识别新印记", self.query(rows, "--links", "--exclude", "甲"))

    def test_reference_negation_and_cross_variant_are_not_sources(self):
        self.actors.pop("new")
        self.actors["alt"] = actor("丙", HEAVY + f"施加{MARK}。")
        for i, phrase in enumerate(["不会施加", "不再施加", "不施加", "若目标被施加", "消耗"]):
            self.actors[str(i)] = actor(str(i), HEAVY + phrase + MARK + "时。")
        rows = self.compile()
        data = json.loads(self.query(rows, "--links=json"))
        entry, read = data["combos"][:2]
        self.assertEqual([s["source"]["id"] for s in entry["alternatives"][0]["triggers"]], ["alt"])
        self.assertEqual(read["alternatives"][0]["prerequisites"], [])

    def test_random_damage_is_not_guaranteed_and_self_does_not_bootstrap(self):
        self.actors = {
            "one": actor("甲", HEAVY + "短暂延迟后<@ba.heal>治疗</>，随机开出以下物品：\n"
                         f"甲：造成{HIT}。\n乙：回复。"),
            "two": actor("乙", f"当小队内其他干员的连携技造成伤害时可以发动。造成{HIT}。")
        }
        rows = self.compile()
        heal, hit = rows["one"]["skills"][0]["facts"][0]["outputs"]
        self.assertTrue(heal["delayed"])
        self.assertNotIn("random", heal)
        self.assertTrue(hit["random"])
        combo = json.loads(self.query(rows, "--links=json"))["combos"][1]
        provider, = combo["alternatives"][0]["triggers"]
        self.assertEqual(provider["source"]["id"], "one")
        self.assertTrue(provider["effect"]["random"])

    def test_joint_states_require_both_and_battle_filter_changes_gaps(self):
        self.actors = {
            "one": actor("甲", HEAVY, f"施加{MARK}。"),
            "two": actor("乙", f"当有敌人同时处于{MARK}和<#ba.other>印记二</>状态时可以发动。")
        }
        rows = self.compile()
        for flags, gaps in [([], ["印记二"]), (["--combo-only"], ["新印记", "印记二"])]:
            b = json.loads(self.query(rows, "--links=json", *flags))["combos"][1]
            self.assertEqual(b["alternatives"][0]["missing"], gaps)

    def test_data_only_override_checks_revision_source_and_wording(self):
        path = self.cache / "mechanism-facts.json"
        row = dict(id="丁3", description="目标身上出现异象。未施加新印记。", source="fixture",
                   events=[dict(event="enter", state=["新印记"])])
        def write(entry, version="v"):
            path.write_text(json.dumps(dict(version=version, rank=9, entries=[entry])))
        write(row)
        result = json.loads(self.query(self.compile(), "--links=json"))["combos"][-1]
        self.assertEqual(result["source"]["origin"], "fixture")
        self.assertEqual(len(result["alternatives"][0]["triggers"]), 1)
        for bad in [dict(row, source=""), dict(row, description="旧"), dict(row, id="不存在"),
                    dict(row, events=[dict(event="other")]), dict(row, events=[dict(event="enter")])]:
            write(bad)
            with self.assertRaises(ValueError):
                self.compile()
        write(row, "v2")
        with self.assertRaises(ValueError):
            self.compile()

    def test_no_known_damage_from_projectile_only(self):
        rows = self.compile()
        event = dict(action="LaunchProjectile", start=8, end=9)
        attach_timing(rows, lambda key: dict(events=[event], stateOps=[]) if key == "乙3" else None, "r")
        skill = rows["enter"]["skills"][0]
        self.assertEqual(skill["facts"][0]["outputs"], [])
        self.assertEqual(skill["timing"]["byId"]["乙3"], [event])
        self.assertNotIn("timing", rows["new"]["skills"][0])

    @unittest.skipUnless(EXE.is_file(), "build xaihi first")
    def test_refresh_and_import_from_new_data_without_character_code(self):
        import hashlib
        import sys
        from source import TABLES
        tables = self.cache / "tables"
        tables.mkdir()
        meta = dict(schemaVersion=1, latest="v", versions=[dict(id="v", tableCfgPath="tables")])
        (self.cache / "manifest.json").write_text(json.dumps(meta))
        patches = {}
        for row in self.actors.values():
            key, = row["skillGroupMap"]["combo"]["skillIdList"]
            patch = dict(skillId=key, level=9, coolDown=12, costValue=0, costType=0, blackboard=[])
            patches[key] = dict(SkillPatchDataBundle=[patch])
        inputs = dict(CharGrowthTable=self.actors, SkillPatchTable=patches)
        files = {}
        for key in TABLES:
            path = tables / (key + ".json")
            data = json.dumps(inputs.get(key, {})).encode()
            path.write_bytes(data)
            files[path.name] = dict(version="v", size=len(data),
                                    md5=hashlib.md5(data, usedforsecurity=False).hexdigest())
        index = dict(schemaVersion=2, revision="r", datasets=dict(json=dict(root="shared", files={})),
                     tableCfgData=dict(versions=dict(v=dict(root="tables", files=files))))
        (self.cache / "asset-sync-index.json").write_text(json.dumps(index))
        refresh = [EXE, "data", "refresh", "--offline", "--cache", self.cache]
        flags = ["data", "roster", "--links=json"]
        text = subprocess.check_output(refresh, text=True)
        self.assertIn("downloaded=0", text)
        query = [EXE, *flags, "--cache", self.cache]
        data = json.loads(subprocess.check_output(query))
        self.assertFalse(data["combos"][-1]["alternatives"])
        # Add only a versioned data file for a new wording; reuse the binary.
        facts = dict(version="v", rank=9, entries=[
            dict(id="丁3", source="fixture", description="目标身上出现异象。未施加新印记。",
                 events=[dict(event="enter", state=["新印记"])])])
        override = self.cache / "mechanism-facts.json"
        override.write_text(json.dumps(facts))
        subprocess.check_output(refresh)
        subprocess.check_output([sys.executable, "-B", Path(__file__).with_name("import_ake.py"),
                                 "--offline", "--cache", self.cache, "--out", self.cache / "out"])
        local = subprocess.check_output(query)
        native = subprocess.check_output([EXE, "--bundle", self.cache / "out/endfield.xaip", *flags],
                                         env={"PATH": ""})
        self.assertEqual(local, native)
        edge, = json.loads(local)["combos"][-1]["alternatives"]
        self.assertEqual(edge["triggers"][0]["source"]["id"], "new")
        facts["version"] = "stale"
        override.write_text(json.dumps(facts))
        self.assertNotEqual(subprocess.run(refresh, capture_output=True).returncode, 0)
        self.assertEqual(subprocess.check_output(query), local)

    def test_unsupported_compound_condition_never_drops_a_guard(self):
        self.actors["read"] = actor("丙", "当敌人蓄力，或主控干员受到攻击后生命值低于40%可以发动。")
        skill = self.compile()["read"]["skills"][0]
        self.assertEqual(skill["facts"][0]["events"], [])
        self.assertIn("生命值低于40%", skill["facts"][0]["trigger"])
        self.assertTrue(any("关联待核对" in gap for gap in skill["gaps"]))
