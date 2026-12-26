import hashlib
import json
import tempfile
import tomllib
import unittest
from pathlib import Path
from unittest.mock import patch

from convert import bind, encode, patch_at, single_segment
from source import branch_stats, roster, select, Source, resolve_profile


class ImportTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cache = Path(tmp.name)
        self.manifest = dict(schemaVersion=1, latest="v2",
                             versions=[dict(id=k, tableCfgPath=k) for k in ("v1", "v2")])
        self.index = dict(schemaVersion=2, revision="r", datasets={"json": {}},
                          tableCfgData={"versions": {k: dict(root=k, files={}) for k in ("v1", "v2")}})

    def test_default_catalog_does_not_load_a_lab_template(self):
        from import_ake import build
        from source import catalog_profile
        from unittest.mock import Mock
        source = Mock(version="v2", revision="r", used={}, assets={"files": {}})
        source.read.return_value = {}
        with patch("import_ake.convert", side_effect=AssertionError("unexpected simulation")):
            _, report, pack, _ = build(source, catalog_profile(), None)
        self.assertIsNone(pack)
        self.assertEqual(report["profile"], {"rank": 9, "operators": {}})
        self.assertEqual(report["assumptions"], [])
        self.assertTrue(all("/" not in c.args[0] for c in source.read.call_args_list))

    def test_patch_must_match_level_and_id_uniquely(self):
        row = dict(skillId="s", level=9, coolDown=15, costType=1, costValue=50)
        rows = [row, dict(row, level=8), dict(row, skillId="t")]
        table = {"s": {"SkillPatchDataBundle": rows}}
        self.assertEqual(branch_stats(table, "s", 9)["coolDown"], 15)
        self.assertIsNone(branch_stats(table, "s", 10))
        self.assertIsNone(branch_stats(table, "missing", 9))
        rows.append(row)
        self.assertIsNone(branch_stats(table, "s", 9))

    def test_roster_resolves_long_ids_without_inventing_missing_text(self):
        name = dict(id=7201533996830628902, text="")
        skill = dict(name=dict(text="示例"), desc=dict(id=0, text=""),
                     skillGroupType=1, skillIdList=["skill"])
        growth = {"char": dict(name=name, rarity=5, charTypeId="Pulse", profession=5, weaponType=2, skillGroupMap={"c": skill})}
        result = roster(growth, {str(name["id"]): "<@tag>测试</>"})
        self.assertEqual(result["char"]["name"], "测试")
        self.assertEqual(result["char"]["skills"][0]["description"], "")

    def test_pin_and_root_mismatch(self):
        self.assertEqual(select(self.manifest, self.index)[0], "v2")
        self.assertEqual(select(self.manifest, self.index, "v1")[0], "v1")
        self.index["tableCfgData"]["versions"]["v2"]["root"] = "other"
        with self.assertRaises(ValueError):
            select(self.manifest, self.index)

    def test_cache_and_integrity(self):
        data = b'{"id":7201533996830628902}'
        record = dict(version="v1", size=len(data),
                      md5=hashlib.md5(data, usedforsecurity=False).hexdigest())
        self.index["tableCfgData"]["versions"]["v1"]["files"]["sample.json"] = record
        with patch("source.fetch", side_effect=[json.dumps(self.manifest).encode(), json.dumps(self.index).encode(), data]) as get:
            source = Source(self.cache, "v1", False)
            for _ in range(2):
                self.assertEqual(source.read("sample.json")["id"], 7201533996830628902)
            self.assertEqual(get.call_count, 3)
            source.commit()
        (self.cache / "v1/sample.json").write_bytes(data.replace(b"7", b"1"))
        with patch("source.fetch", side_effect=AssertionError("unexpected download")):
            self.assertIsNone(source.read("sample.json", cached_only=True))
        with self.assertRaisesRegex(ValueError, "stale"):
            Source(self.cache, "v1", True).read("sample.json")

    def test_failed_refresh_preserves_previous_snapshot(self):
        old = b'{"v": 0}'
        new = b'{  "v": 1 }'
        record = dict(version="v2", size=len(new),
                      md5=hashlib.md5(new, usedforsecurity=False).hexdigest())
        self.index["tableCfgData"]["versions"]["v2"]["files"] = dict(a=record, b=record)
        (self.cache / "v2").mkdir()
        (self.cache / "v2/a").write_bytes(old)
        (self.cache / "manifest.json").write_bytes(old)
        with patch("source.fetch", side_effect=[json.dumps(self.manifest).encode(),
                                                json.dumps(self.index).encode(), new, b"bad"]):
            source = Source(self.cache, None, False)
            self.assertEqual(source.read("a"), {"v": 1})
            with self.assertRaisesRegex(ValueError, "MD5 mismatch"):
                source.read("b")
        self.assertEqual((self.cache / "manifest.json").read_bytes(), old)
        self.assertEqual((self.cache / "v2/a").read_bytes(), old)

    def test_per_hit_and_timing(self):
        action = {"code": "C"}
        segment = dict(duration=28, hits=[dict(at=3), dict(at=7)])
        row = dict(blackboard=[dict(key="atk_scale", value=0.27),
                               dict(key="display_atk_scale", value=0.54)],
                   costType=1, costValue=100.0, coolDown=20.0)
        bind(action, segment, row, 30)
        self.assertEqual(action["cooldown_frames"], 600)
        self.assertEqual(action["cost_sp"], 100)
        self.assertEqual(segment["hits"], [dict(at=3, coeff=0.27), dict(at=7, coeff=0.27)])
        self.assertEqual(tomllib.loads(encode(segment).decode()), segment)

    def test_inline_mapping_requires_explicit_variant(self):
        group = dict(skillGroupType=1, skillIdList=["s"])
        growth = {"x": dict(skillGroupMap={"g": group})}
        action = dict(code="C", single_hit={})
        profile = dict(rank=9, operators=[dict(id="a", source_id="x", actions=[action])])
        mapping, pack = resolve_profile(profile, growth)
        self.assertEqual(mapping["operators"]["a"]["C"], ["s"])
        self.assertNotIn("source_id", pack["operators"][0])
        group["skillIdList"].append("variant")
        with self.assertRaisesRegex(ValueError, "a.C: set skill_ids"):
            resolve_profile(profile, growth)
        action["skill_ids"] = ["variant"]
        self.assertEqual(resolve_profile(profile, growth)[0]["operators"]["a"]["C"], ["variant"])
        action["skill_ids"] = ["foreign"]
        with self.assertRaisesRegex(ValueError, "invalid skill_ids"):
            resolve_profile(profile, growth)

    def test_single_hit_requires_unambiguous_damage_and_matching_keys(self):
        scale = dict(useBlackboardKey=True, blackboardKey="atk_scale")
        poise = dict(useBlackboardKey=True, blackboardKey="poise")
        units = [dict(damageAttributeType="Hp", atkScale=scale),
                 dict(damageAttributeType="Poise", poiseCalculation=dict(value=poise))]
        damage = {"$type": "DamageAction", "isEnable": True, "damageUnits": units}
        seq = dict(actionData=[damage])
        span = dict(_startFrame=13, _sequenceActionData=seq)
        raw = dict(skillId="s", exclusiveFrame=32, actionGroupData=dict(timelineActions=[span]))
        row = dict(blackboard=[dict(key="atk_scale"), dict(key="poise")])
        self.assertEqual(single_segment(raw, {"consume_enemy": "x"}, 30, row),
                         dict(duration=32, hits=[dict(at=13, consume_enemy="x")]))
        for obj, change in [(seq, dict(onlyExecuteWhenSourceIsGuard=True)),
                            (seq, dict(actionData=[damage, damage])),
                            (seq, dict(actionData=[damage, {"$type": "LaunchProjectile", "isEnable": True}])),
                            (units[0], dict(onlyEnableForMainChar=True)),
                            (scale, dict(blackboardKey="atk_scale_total")),
                            (raw, dict(exclusiveFrame=13))]:
            with patch.dict(obj, change), self.assertRaisesRegex(ValueError, "explicit segments"):
                single_segment(raw, {}, 30, row)

    def test_no_implicit_rank_fallback(self):
        patches = {"s": {"SkillPatchDataBundle": [dict(skillId="s", level=1)]}}
        with self.assertRaises(ValueError):
            patch_at(patches, "s", 9)
