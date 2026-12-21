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
