import unittest
from roster import render, select


def actor(name, rarity, description):
    return dict(name=name, rarity=rarity, charTypeId="Pulse", profession=1, weaponType=2,
                skills=[dict(type=0, name="普攻", description="普通攻击"),
                        dict(type=3, name="连携", description=description)])


class RosterTests(unittest.TestCase):
    def setUp(self):
        self.rows = {"a": actor("甲", 5, "重击后"),
                     "b": actor("乙", 6, "受击后"),
                     "c": actor("乙", 6, "受击后"),
                     "d": actor("乙", 6, "治疗后"),
                     "e": actor("丙", 4, "")}

    def test_union_and_aliases(self):
        result = render(dict(operators=self.rows, version="v1"), {5}, {"乙", "a"}, True)
        self.assertEqual(result.count("【乙】"), 1)
        self.assertEqual(result.count("重击后"), 1)
        self.assertEqual(result.count("受击后"), 1)
        self.assertIn("治疗后", result)
        self.assertNotIn("普通攻击", result)
        self.assertNotIn("丙", result)

    def test_exact_id_or_multiple_rarities(self):
        self.assertEqual(select(self.rows, set(), {"c"}), {"乙": [("c", self.rows["c"])]})
        self.assertEqual(set(select(self.rows, {4, 5}, set())), {"甲", "丙"})

    def test_unknown_name_and_stale_index_fail_explicitly(self):
        with self.assertRaisesRegex(ValueError, "丁"):
            select(self.rows, {5}, {"丁"})
        with self.assertRaisesRegex(ValueError, "offline"):
            select({"old": {"name": "旧"}}, {5}, set())

    def test_must_never_grants_ownership(self):
        index = dict(operators=self.rows, version="v1")
        for must, exclude, reason in [
            ({"乙"}, set(), "持有范围缺少必带"),
            ({"甲"}, {"甲"}, "冲突"),
            (set(), {"未知名"}, "未知干员名"),
        ]:
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                render(index, {5}, set(), True, must, exclude)
        text = render(index, {5, 6}, set(), True, {"甲"}, {"乙"})
        self.assertIn("甲(必带)", text)
        self.assertNotIn("乙", text)

    def test_combo_only_keeps_branch_order_and_unknowns(self):
        self.rows["a"]["skills"][1].update(
            ids=["one", "two", "three"],
            stats=[dict(coolDown=15, costType=1, costValue=50),
                   dict(coolDown=0, costType=0, costValue=0), None])
        text = render(dict(operators=self.rows, version="v1", rank=9),
                      {5}, set(), False, combo_only=True)
        self.assertIn("等级9", text)
        self.assertIn("one CD15s 技力50/two CD0s 能量0/three 未知", text)
        self.assertNotIn("普通攻击", text)

    def test_pre_patch_index_keeps_text_without_inventing_zero(self):
        text = render(dict(operators=self.rows, version="old"), {5}, set(), True)
        self.assertIn("连携[未知] 重击后", text)
        self.assertNotIn("CD0", text)

    def test_overview_preserves_combo_and_marks_literal_hints(self):
        self.rows["a"]["skills"].append(
            dict(type=1, name="格挡", description="仅在首次格挡时获得庇护"))
        index = dict(operators=self.rows, version="v1")
        brief = render(index, {5}, set(), False, overview=True)
        self.assertIn("重击后", brief)
        self.assertIn("庇护", brief)
        self.assertIn("不代表可用", brief)
        self.assertNotIn("首次", brief)
        self.assertIn("仅在首次格挡时获得庇护", render(index, {5}, set(), True))

    def test_too_many_mandatory_names(self):
        for name in ["丁", "戊"]:
            self.rows[name] = actor(name, 5, "重击后")
        with self.assertRaisesRegex(ValueError, "超过四人"):
            render(dict(operators=self.rows), set(), set(), True, set("甲乙丙丁戊"))
