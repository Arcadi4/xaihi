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
        query("--add", "骏卫")
        query(*args)
        query(*args[:4], sheet.with_suffix(".json"), *args[5:])
        plan = json.loads(sheet.with_suffix(".json").read_text())
        self.assertEqual(plan["steps"], [dict(slot=1, action="连携", skill="示例",
                                               source_skill_ids=["s"], instruction="<b> &")])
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
        for flags in ([], ["--compact"], ["--overview"], ["--combo-only"],
                      ["--compact", "--combo-only"]):
            expected = render(dict(version="fixture", rank=9, operators=self.rows),
                              {5}, {"乙"}, "--compact" in flags, {"甲"}, {"乙"},
                              "--combo-only" in flags, "--overview" in flags)
            args = ["data", "roster", "--rarity", "5", "--include", "乙",
                    "--must", "甲", "--exclude", "乙", *flags]
            self.assertEqual(self.cli(*args), expected + "\n")
            exe = os.getenv("XAIHI_TEST_BIN", ROOT / "target/release/xaihi")
            cached = subprocess.check_output([exe, *args, "--cache", cache], text=True)
            self.assertEqual(cached, expected + "\n")
        self.assertIn("缺少必带", self.cli("data", "roster", "--include", "甲",
                                      "--must", "乙", success=False))
