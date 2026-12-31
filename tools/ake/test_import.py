import hashlib
import json
import tempfile
import tomllib
import unittest
from pathlib import Path
from unittest.mock import patch

from convert import bind, encode, patch_at, single_segment
from source import rank_patch, roster, select, Source, resolve_profile


class ImportTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cache = Path(tmp.name)
        self.manifest = dict(schemaVersion=1, latest="v2",
                             versions=[dict(id=k, tableCfgPath=k) for k in ("v1", "v2")])
        self.index = dict(schemaVersion=2, revision="r", datasets={"json": {}},
                          tableCfgData={"versions": {k: dict(root=k, files={}) for k in ("v1", "v2")}})

    def test_download_errors_give_an_action_without_raw_worker_output(self):
        from source import DownloadError, refresh_error
        for error, offline, label in [
            (DownloadError(28, "curl: (28) /private"), False, "超时"),
            (DownloadError(60, "certificate"), False, "安全连接"),
            (FileNotFoundError(2, "absent", "curl"), False, "安装 curl"),
            (PermissionError(13, "private"), False, "权限"),
            (ValueError("stale"), True, "xaihi data refresh"),
        ]:
            message = refresh_error(error, offline, None)
            self.assertIn(label, message)
            self.assertNotIn("private", message)
            self.assertNotIn("Errno", message)

    def test_default_catalog_does_not_load_a_lab_template(self):
        from import_ake import build
        from source import catalog_profile
        from unittest.mock import Mock
        source = Mock(cache=self.cache, version="v2", revision="r", used={}, assets={"files": {}})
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
        self.assertEqual(rank_patch(table, "s", 9)["coolDown"], 15)
        self.assertIsNone(rank_patch(table, "s", 10))
        self.assertIsNone(rank_patch(table, "missing", 9))
        rows.append(row)
        self.assertIsNone(rank_patch(table, "s", 9))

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

    def test_placeholder_needs_consensus_and_unique_keys(self):
        from source import bindings
        text = "{limit:0%},{delay:0.0},{count:0},{other:unknown}"
        row = dict(blackboard=[dict(key="limit", value=0.6000000238418579),
                               dict(key="delay", value=0.30000001192092896),
                               dict(key="count", value=3)])
        self.assertEqual(bindings(text, [row, row]),
                         {"{limit:0%}": "60%", "{delay:0.0}": "0.3", "{count:0}": "3"})
        for bad in [None, {}, dict(blackboard=[dict(key="count", value=4)]),
                    dict(blackboard=[dict(key="count", value=3, valueStr="dynamic")]),
                    dict(blackboard=[dict(key="count", value=3)] * 2)]:
            self.assertEqual(bindings(text, [row, bad]), {})
        self.assertEqual(bindings(text, []), {})


class WordingTests(unittest.TestCase):
    def combo(self, text):
        from source import annotate
        body = dict(description=text)
        gaps = annotate(body, True, {})
        self.assertEqual(body["description"], text)
        return body, gaps

    def test_preserve_negation_same_target_and_all_alternatives(self):
        for condition in ("主控干员对处于标记或导电状态的目标进行重击后",
                          "当主控干员对不处于标记状态的敌人造成重击时",
                          "当有敌人进入导电状态或导电状态被消耗后",
                          "当身上黏附有道具的敌人进入冻结或定身状态时",
                          "在拥有至少一枚令牌的情况下，有敌人受到伤害或进入失衡时",
                          "当敌人蓄力，或主控干员受到攻击后生命值低于40%"):
            body, gaps = self.combo(condition + "可以发动。")
            self.assertEqual(body["trigger"], condition)
            self.assertFalse(gaps)

    def test_missing_condition_or_placeholder_stays_unknown(self):
        for text in ("", "未给触发条件。", "未命中不可以发动。", "受到攻击后自动发动。"):
            body, gaps = self.combo(text)
            self.assertNotIn("trigger", body)
            self.assertIn("触发条件未识别", gaps)
        body, gaps = self.combo("达到{n:0}层时可以发动。")
        self.assertIn("{n:0}", body["trigger"])
        self.assertIn("有未解析数值", gaps)

    def test_only_explicit_list_is_random_and_delay_is_unknown(self):
        body, gaps = self.combo("受到攻击后可以发动。短暂延迟后治疗周围友方，随机开出一个以下物品：\n"
                                "甲：伤害。\n乙：治疗自身。\n属性提高治疗量。")
        base, random, note = body["effects"]
        self.assertEqual(base, {"text": "短暂延迟后治疗周围友方，"})
        self.assertEqual(random["choices"], ["甲：伤害。", "乙：治疗自身。"])
        self.assertEqual(note["text"], "属性提高治疗量。")
        self.assertIn("说明未列各选项概率", gaps)
        self.assertIn("说明未列具体延迟", gaps)
        _, gaps = self.combo("受击后可以发动。延迟开启，随机开出以下物品：\n甲：恢复。")
        self.assertIn("随机选项不完整", gaps)

    def test_hit_miss_chance_and_delay_keep_local_wording(self):
        text = ("丢出物品，命中敌人后恢复技力，之后物品随机落下。未命中敌人时，消耗标记。"
                "恢复技力，有一定概率额外恢复。物品延迟1.5秒后爆炸。")
        body, gaps = self.combo("敌人失衡后可以发动。" + text)
        self.assertEqual(body["effects"], [dict(text=text, delaysSeconds=[1.5])])
        self.assertFalse(gaps)
