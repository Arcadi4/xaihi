import json
import os
import sqlite3
import subprocess
import tempfile
import tomllib
import unittest
from contextlib import closing
from pathlib import Path

from source import resolve_profile
from roster import render
from xaip import write_bundle


ROOT = Path(__file__).resolve().parents[2]


class SnapshotTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.bundle = Path(tmp.name) / "test.xaip"
        self.report = dict(version="fixture", profile=dict(rank=9), sharedRevision="rev")
        self.pack = tomllib.loads((ROOT / "fixtures/packs/chain-lab.toml").read_text())
        actor = dict(name="甲", rarity=5, charTypeId="Pulse", profession=2, weaponType=1,
                     skills=[dict(type=3, name="示例", description="重击后", ids=["s"]),
                             dict(type=1, name="治疗", description="首次格挡时治疗")])
        self.rows = {"a": actor, "b": actor, "c": dict(actor, name="乙", rarity=6)}
        write_bundle(self.bundle, self.report, {}, self.rows, [self.pack])

    def test_failed_rebuild_keeps_existing_snapshot(self):
        before = self.bundle.read_bytes()
        with self.assertRaises(sqlite3.IntegrityError):
            write_bundle(self.bundle, self.report, {}, self.rows, [self.pack, self.pack])
        self.assertEqual(self.bundle.read_bytes(), before)

    def test_portable_snapshot(self):
        with closing(sqlite3.connect(self.bundle)) as db:
            self.assertEqual(db.execute("PRAGMA application_id").fetchone()[0], int.from_bytes(b"XAIP", "big"))
            self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0], 1)
            self.assertEqual(json.loads(db.execute("SELECT payload FROM programs").fetchone()[0]), self.pack)
            self.assertEqual(db.execute("SELECT version,rank FROM manifest").fetchone(), ("fixture", 9))

    def cli(self, *args, success=True):
        exe = os.getenv("XAIHI_TEST_BIN", ROOT / "target/release/xaihi")
        if not Path(exe).is_file():
            self.skipTest("build xaihi first for CLI round trips")
        result = subprocess.run([Path(exe).resolve(), "--bundle", self.bundle, *args],
                                cwd=self.bundle.parent, env={"PATH": ""}, capture_output=True,
                                text=True)
        self.assertEqual(result.returncode == 0, success, result.stderr)
        return result.stdout if success else result.stderr

    def require_lab(self):
        if "lab-guide" not in self.cli("--help"):
            self.skipTest("lab-only test, run with XAIHI_TEST_BIN set to the lab build")

    def test_catalog_without_battle_programs(self):
        write_bundle(self.bundle, self.report, {}, self.rows, [])
        self.assertIn("甲", self.cli("data", "roster", "--include", "a", "--compact"))
        with closing(sqlite3.connect(self.bundle)) as db:
            self.assertEqual(db.execute("SELECT count(*) FROM programs").fetchone(), (0,))

    def test_simulation_without_python_or_source_directory(self):
        self.require_lab()
        self.assertEqual(self.cli("data", "packs"), "chain-lab\n")
        self.cli("simulate", "--axis", ROOT / "fixtures/axis/chain-ok.xai")
        self.cli("validate", "--axis", ROOT / "fixtures/axis/perlica-basic.xai", success=False)
        with closing(sqlite3.connect(self.bundle)) as db:
            db.execute("UPDATE programs SET payload='{}'")
            db.commit()
        self.assertIn("invalid XAIP", self.cli("data", "pool", success=False))

    def test_physical_chain_threshold(self):
        self.require_lab()
        # Stand in for the two rank patches without requiring a network or cache.
        folder = ROOT / "fixtures/physical"
        profile = tomllib.loads((ROOT / "tools/ake/physical.toml").read_text())
        groups = {k: dict(skillGroupType=k, skillIdList=[str(k)]) for k in (1, 3)}
        growth = {op["source_id"]: dict(skillGroupMap=groups) for op in profile["operators"]}
        _, pack = resolve_profile(profile, growth)
        for actor in pack["operators"]:
            actor["name"] = actor["id"]
            action = actor["actions"][0]
            action["cooldown_frames"] = 0
            action["segments"] = [dict(duration=2, hits=[dict(action.pop("single_hit"), at=1, coeff=1.0)])]
        pack["operators"][0]["actions"][0]["cost_sp"] = 100
        combo = pack["operators"][1]["actions"][0]
        write_bundle(self.bundle, self.report, {}, self.rows, [pack])
        pool = self.cli("data", "pool")
        self.assertIn("possible=chen.C", pool)
        self.assertIn("consume-enemy=BREACH", pool)
        axis = folder / "chain.xai"
        short = self.bundle.with_suffix(".xai")
        short.write_text("".join(line for line in axis.read_text().splitlines(True) if "lift4" not in line))
        self.assertIn("opened=1 refreshed=0 consumed=1", self.cli("analyze", "--axis", axis, "--compact"))
        self.assertIn("never-ready=1", self.cli("analyze", "--axis", short, "--compact"))
        for count in (0, 5):
            combo["trigger_stacks"] = count
            write_bundle(self.bundle, self.report, {}, self.rows, [pack])
            self.assertIn("invalid stack threshold", self.cli("data", "pool", success=False))

    def test_evidence_is_optional_and_read_only(self):
        self.assertIn("no evidence", self.cli("data", "evidence", success=False))
        entry = dict(evidenceOnly=True, status="notIndexed")
        write_bundle(self.bundle, self.report, {"mechanics": {"buff/a": entry}},
                     self.rows, [self.pack])
        self.assertEqual(json.loads(self.cli("data", "evidence", "buff/a")), entry)
        self.cli("data", "evidence", "buff/unknown", success=False)

    def test_unsupported_schema(self):
        with closing(sqlite3.connect(self.bundle)) as db:
            db.execute("PRAGMA user_version=99")
        self.assertIn("unsupported schema", self.cli("data", "evidence", success=False))

    def test_owned_snapshot_and_player_sheet(self):
        self.rows.update(d=dict(self.rows["a"], name="骏卫", rarity=6),
                         e=dict(self.rows["a"], name="丁", rarity=4))
        write_bundle(self.bundle, self.report, {}, self.rows, [self.pack])
        def query(*args, **kw):
            return self.cli("data", "roster", *args, **kw)

        owned = self.bundle.parent / ".xaihi/owned.txt"
        self.assertIn("骏卫", query("--include", "甲,俊卫", "--save-owned", success=False))
        self.assertFalse(owned.exists())
        self.assertEqual(query("--include", "甲,俊卫", "--names"), "名单（1） 甲\n")
        query("--rarity", "5", "--include", "乙,丁", "--save-owned")
        before = owned.read_bytes()
        query("--include", "甲", "--save-owned", success=False)
        query("--add", "俊卫", success=False)
        self.assertEqual(owned.read_bytes(), before)
        self.assertNotIn("骏卫", query("--owned", "--include", "甲,骏卫", "--names"))
        query("--owned", "--must", "骏卫", success=False)
        sheet = self.bundle.with_suffix(".html")
        args = ("--owned", "--include", "乙,甲,丁,骏卫", "--export", sheet, "--step", "乙/连携 <b> &")
        query(*args, success=False)
        self.assertFalse(sheet.exists())
        query("--add", "骏卫", "--potential", "骏卫=0")
        query(*args)
        query(*args[:4], sheet.with_suffix(".json"), *args[5:])
        plan = json.loads(sheet.with_suffix(".json").read_text())
        self.assertEqual(plan["steps"], [dict(slot=1, action="连携", skill="示例",
                                               source_skill_ids=["s"], instruction="<b> &")])
        self.assertEqual(plan["members"][3]["potential"], 0)
        self.assertNotIn("potential", plan["members"][0])
        self.assertEqual(plan["members"][0]["source_ids"], ["c"])
        self.assertEqual(plan["members"][1]["source_ids"], ["a", "b"])
        query(*args[:4], sheet.with_name("bad.html"), "--step", "丙/连携 测试", success=False)
        text = sheet.read_text()
        self.assertIn("&lt;b&gt; &amp;", text)
        self.assertIn("主控</small><b>乙", text)
        self.assertIn("href='#note-1'", text)
        self.assertIn("id='note-1'", text)
        query(*args, success=False)
        query("--remove", "骏卫")
        self.assertEqual(owned.read_bytes(), before)

    def test_edits_preserve_unrelated_lines(self):
        def edit(*args, **kw):
            return self.cli("data", "roster", *args, **kw)

        owned = self.bundle.parent / ".xaihi/owned.txt"
        owned.parent.mkdir()
        original = " 乙 \r\n\r\n".encode()
        owned.write_bytes(original)
        edit("--add", "甲,甲,乙")
        self.assertEqual(owned.read_bytes(), original + "甲\r\n".encode())
        edit("--potential", "甲=5")
        self.assertEqual(owned.read_bytes(), original + "甲\tP5\r\n".encode())
        for bad in ("甲=6", "甲=-1", "甲=5,甲=4", "丙=3"):
            edit("--potential", bad, success=False)
        self.assertEqual(owned.read_bytes(), original + "甲\tP5\r\n".encode())
        edit("--potential", "甲=?")
        self.assertEqual(owned.read_bytes(), original + "甲\r\n".encode())
        edit("--remove", "甲", "--add", "乙")
        self.assertEqual(owned.read_bytes(), original)
        owned.write_text("乙")
        edit("--add", "甲")
        self.assertEqual(owned.read_bytes(), "乙\n甲\n".encode())
        edit("--remove", "乙", "--add", "甲,乙", success=False)
        self.assertEqual(owned.read_bytes(), "乙\n甲\n".encode())

    def test_timeline_and_gear_checks(self):
        self.rows.update(d=dict(self.rows["a"], name="丙"), e=dict(self.rows["a"], name="丁"))
        catalog = dict(weapons=dict(w=dict(name="剑", data=dict(weaponType=1, weaponSkillList=["atk"])),
                                    x=dict(name="弓", data=dict(weaponType=2))),
                       equipment=dict(b=dict(name="甲衣", data=dict(partType=0, minWearLv=70,
                                             displayAttrModifiers=[dict(packAttrType="Str")]))))
        write_bundle(self.bundle, self.report, catalog, self.rows, [self.pack])
        items = self.cli("data", "roster", "--include", "甲", "--gear-options", "甲衣")
        self.assertIn("剑", items)
        self.assertIn("Str", items)
        self.assertNotIn("弓", items)
        dest = self.bundle.with_suffix(".json")
        base = ["data", "roster", "--include", "甲,乙,丙,丁", "--export", dest, "--step", "甲/战技@2.5"]
        for flag, value in [("--step", "丙/连携@1"), ("--step", "丙/战技"),
                            ("--step", "丙/战技@NaN"), ("--loadout", "甲/弓/-/-/-/-"),
                            ("--loadout", "甲/剑/-/甲衣/-/-"), ("--loadout", "戊/剑/-/-/-/-")]:
            self.cli(*base, flag, value, success=False)
            self.assertFalse(dest.exists())
        self.cli(*base, "--step", "乙/连携@择机 受击时", "--loadout", "甲/剑/甲衣/-/-/-")
        plan = json.loads(dest.read_text())
        self.assertEqual(plan["steps"][0]["at_seconds"], 2.5)
        self.assertTrue(plan["steps"][1]["situational"])
        self.assertEqual(plan["members"][0]["loadout"][1]["level"], 70)
        self.assertFalse(plan["simulated"])

    def test_native_views_match_source(self):
        cache = self.bundle.parent
        (cache / "roster.json").write_text(json.dumps(dict(
            version="fixture", rank=9, operators=self.rows)))
        for flags in ([], ["--full"], ["--full", "--combo-only"], ["--compact"], ["--overview"], ["--combo-only"],
                      ["--compact", "--combo-only"]):
            expected = render(dict(version="fixture", rank=9, operators=self.rows),
                              {5}, {"乙"}, "--full" not in flags, {"甲"}, {"乙"},
                              "--combo-only" in flags, "--overview" in flags)
            args = ["data", "roster", "--rarity", "5", "--include", "乙",
                    "--must", "甲", "--exclude", "乙", *flags]
            self.assertEqual(self.cli(*args), expected + "\n")
            exe = os.getenv("XAIHI_TEST_BIN", ROOT / "target/release/xaihi")
            cached = subprocess.check_output([exe, *args, "--cache", cache], text=True)
            self.assertEqual(cached, expected + "\n")
        self.assertIn("缺少必带", self.cli("data", "roster", "--include", "甲",
                                      "--must", "乙", success=False))

    def test_default_card_and_legacy_aliases_omit_ids_and_normal_attacks(self):
        self.rows["a"]["skills"].append(dict(type=0, name="普通攻击", description="四段攻击"))
        write_bundle(self.bundle, self.report, {}, self.rows, [])
        args = ("data", "roster", "--include", "a")
        default = self.cli(*args)
        self.assertIn("重击后", default)
        self.assertNotIn("四段攻击", default)
        self.assertNotIn("profession=", default)
        self.assertEqual(default, self.cli(*args, "--compact"))
        self.assertEqual(default, self.cli(*args, "--mechanics", "--compact"))
        full = self.cli(*args, "--full")
        self.assertIn("四段攻击", full)
        self.assertIn("profession=", full)
        self.assertIn("s 未知", full)
        self.cli(*args, "--full", "--overview", success=False)

    def test_misaligned_branch_stats_are_not_assigned_to_another_skill(self):
        self.rows["a"]["skills"][0].update(ids=["s", "t"], stats=[None])
        cache = self.bundle.parent
        (cache / "roster.json").write_text(json.dumps(dict(version="v1", rank=9, operators=self.rows)))
        exe = os.getenv("XAIHI_TEST_BIN", ROOT / "target/release/xaihi")
        if not Path(exe).is_file():
            self.skipTest("build xaihi first for CLI round trips")
        for flags in ([], ["--mechanics=json"], ["--mechanics=gaps"]):
            result = subprocess.run([exe, "data", "roster", "--cache", cache, *flags],
                                    capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("技能 ID 与分支数值数量不符", result.stderr)

    def test_mechanics_cache_and_standalone_with_modes_and_repeated_terms(self):
        from source import roster
        group = dict(name=dict(text="新技能"), desc=dict(text=""), skillGroupType=3, skillIdList=["s"],
                     conditionId1="armed", conditionId2="plain",
                     conditionName1=dict(text="条件一"), conditionName2=dict(text="条件二"),
                     conditionDesc1=dict(text="/*状态成立*/"), conditionDesc2=dict(text="其他状态"),
                     conditionPostDesc1=dict(text="当有敌人进入{count:0}层<#ba.mark>标记</>状态时可以发动。\n"
                                             "延迟1.5秒后施加<#ba.mark>标记</>，随机开出以下物品：\n"
                                             "甲：<@ba.heal>治疗</>。\n乙：移除<#ba.mark>标记</>。"),
                     conditionPostDesc2=dict(text="受击后可以发动。\n<@ba.info>注释一。若状态消失，补充说明。</>"))
        patch = dict(skillId="s", level=9, coolDown=18, costType=0, costValue=0,
                     blackboard=[dict(key="count", value=2)],
                     subDescDataList=[dict(name=dict(text="标记时长（秒）"), desc="5", conditionId="armed")])
        actor = dict(name=dict(text="甲"), rarity=5, charTypeId="Pulse", profession=1,
                     weaponType=2, skillGroupMap={"g": group})
        rows = roster({"a": actor}, {}, {"s": {"SkillPatchDataBundle": [patch]}}, 9)
        write_bundle(self.bundle, self.report, {}, rows, [])
        cache = self.bundle.parent
        (cache / "roster.json").write_text(json.dumps(dict(version="fixture", rank=9, operators=rows)))
        args = ["data", "roster", "--include", "甲", "--must", "甲", "--combo-only"]
        exe = os.getenv("XAIHI_TEST_BIN", ROOT / "target/release/xaihi")
        for flag in ("--mechanics", "--mechanics=json"):
            out = self.cli(*args, flag)
            cached = subprocess.check_output([exe, *args, flag, "--cache", cache], text=True)
            self.assertEqual(cached, out)
            if flag == "--mechanics":
                self.assertEqual(out, self.cli(*args))
                self.assertIn("(条件一)标记时长（秒）=5", out)
                self.assertIn("当有敌人进入2层标记状态时", out)
                self.assertNotIn("说明缺失", out)
                self.assertIn("随机追加", out)
                self.assertIn("必带", out)
        data = json.loads(out)
        self.assertEqual(data["schema"], "xaihi.mechanics.v1")
        self.assertFalse(data["simulated"])
        op, = data["operators"]
        self.assertTrue(op["required"])
        skill, = op["variants"][0]["skills"]
        self.assertEqual(skill, rows["a"]["skills"][0])
        self.assertEqual(skill["ids"], ["s"])
        first, second = skill["modes"]
        self.assertEqual(first["when"], "状态成立")
        self.assertEqual(first["trigger"], "当有敌人进入2层标记状态时")
        self.assertIn("{count:0}", first["description"])
        self.assertEqual(second["trigger"], "受击后")
        self.assertEqual(second["terms"][0]["tag"], "@ba.info")
        main, random = first["effects"]
        self.assertEqual(main["delaysSeconds"], [1.5])
        self.assertEqual(random["choices"], ["甲：治疗。", "乙：移除标记。"])
        self.assertEqual([t["text"] for t in first["terms"]], ["标记", "标记", "治疗", "标记"])
        raw = first["description"].encode()
        offsets = [t["offset"] for t in first["terms"]]
        self.assertEqual(offsets, sorted(set(offsets)))
        for term in first["terms"]:
            self.assertTrue(raw[term["offset"]:].startswith(term["text"].encode()))
        self.assertEqual(json.loads(self.cli(*args, "--mechanics=json", "--compact")), data)
        summary = self.cli(*args, "--mechanics=gaps")
        self.assertIn("1/1", summary)
        self.assertIn("[条件一]", summary)
        self.assertNotIn("[条件二]", summary)
        self.assertNotIn("术语位置", summary)

    def test_mechanics_honors_selection_and_never_edits(self):
        args = ("data", "roster", "--mechanics=json", "--rarity", "5", "--must", "甲")
        result = json.loads(self.cli(*args))
        op, = result["operators"]
        self.assertEqual([v["id"] for v in op["variants"]], ["a", "b"])
        self.assertEqual([s["type"] for s in op["variants"][0]["skills"]], [3, 1])
        self.assertTrue(op["variants"][0]["skills"][0]["gaps"])
        for flag in ("--overview", "--names", "--save-owned", "--add=甲", "--remove=乙",
                     "--gear-options=all", "--export=plan.json"):
            self.cli("data", "roster", "--include", "甲", "--mechanics", flag, success=False)
        self.assertFalse((self.bundle.parent / ".xaihi/owned.txt").exists())
        self.cli("data", "roster", "--include", "甲", "--save-owned")
        self.cli("data", "roster", "--owned", "--mechanics", "--must", "乙", success=False)
