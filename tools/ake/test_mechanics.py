import unittest
from unittest.mock import Mock

from mechanics import audit, describe


def span(frame, kind, enabled=True, **fields):
    action = {"$type": f"Beyond.Gameplay.Core.{kind}+Data, Gameplay.Beyond",
              "isEnable": enabled, **fields}
    return dict(_startFrame=frame, _endFrame=frame,
                _sequenceActionData=dict(actionData=[action]))


class EvidenceTests(unittest.TestCase):
    def setUp(self):
        self.catalog = dict(operators={"a": dict(skillGroups={"e": ["x"]})},
                            weapons={"w": dict(data=dict(weaponSkillList=["x", "y"]))},
                            suits={"s": dict(list=[dict(skillID="y")])})
        self.profile = dict(operators={})
        self.files = {"SkillData/x.json": dict(skillId="x", buffs=[dict(buffId="b")]),
                      "SkillData/y.json": dict(skillId="y"),
                      "BuffData/b.json": dict(id="b", nested=[dict(buffId="b"), dict(buffId="c")])}
        self.source = Mock(version="1", revision="r", assets=dict(files=self.files))
        self.source.read.side_effect = lambda name, **kw: self.files[name]

    def test_timeline_is_evidence_not_hits(self):
        raw = dict(actionGroupData=dict(timelineActions=[
            span(24, "LaunchProjectile", projectileId="proj"),
            span(0, "TimeDilationAction", useTimeScaleForSkillCdTick=False),
            span(1, "DamageAction", enabled=False), span(2, "UnknownAction")]))
        data = describe(raw, "skill")
        self.assertEqual([e["action"] for e in data["events"]], ["TimeDilationAction", "LaunchProjectile"])
        self.assertFalse(data["events"][0]["useTimeScaleForSkillCdTick"])
        self.assertEqual(data["events"][1]["start"], 24)
        self.assertEqual(data["otherActions"], {"UnknownAction": 1})

    def test_state_operations_preserve_branch_gates_without_claiming_hits(self):
        def seq(kind, **fields):
            return span(0, kind, **fields)["_sequenceActionData"]
        check = seq("CheckBuffStackNumAdvanced", buffSettings=dict(checkType="Tag"),
                    limitSkillCastId=True, checkTarget=dict(targetSource="Context", targetGroupKey="enemy"))
        yes = seq("CreateBuffAction", buffs=[dict(buffId="unused", readIdFromBlackboard=True, buffIdKey="slot")])
        no = seq("FinishBuffAdvanced", finishAll=True)
        row = span(17, "IfElseAction", conditionAction=check, succeedActions=yes, failActions=no)
        row["_sequenceActionData"]["onlyExecuteWhenSourceIsGuard"] = True
        result = describe(dict(actionGroupData=dict(timelineActions=[row])), "skill")
        self.assertEqual(result["events"], [])
        test, create, finish = result["stateOps"]
        self.assertEqual(test["target"]["targetGroupKey"], "enemy")
        self.assertTrue(test["limitSkillCastId"])
        self.assertEqual(create["path"], [0, 0, "succeedActions", 0])
        self.assertEqual(create["buffs"], [dict(buffIdKey="slot")])
        self.assertIn("onlyExecuteWhenSourceIsGuard", finish["gates"])
        self.assertEqual(finish["path"], [0, 0, "failActions", 0])
        row["_sequenceActionData"]["actionData"][0]["isEnable"] = False
        self.assertEqual(describe(dict(actionGroupData=dict(timelineActions=[row])), "skill")["stateOps"], [])

    def test_shared_assets_cycles_and_missing_links(self):
        result = audit(self.source, self.catalog, self.profile, requested=["skill/x"])
        self.assertEqual(result["skill/x"]["owners"], ["operator/a", "weapon/w"])
        self.assertEqual(result["skill/y"]["owners"], ["suit/s", "weapon/w"])
        self.assertEqual(result["buff/c"]["status"], "notIndexed")
        self.assertEqual(result["summary"]["counts"]["skill"], {"inspected": 2})
        self.assertEqual([c.kwargs["cached_only"] for c in self.source.read.call_args_list],
                         [False, False, True])

    def test_blackboard_keys_remain_distinct_from_stack_counts(self):
        binding = dict(targetKey="count", inputValueKey="power", useDirectValue=False)
        operand = dict(useBlackboardKey=True, blackboardKey="stored", value=0)
        data = describe(dict(actionGroupData=dict(timelineActions=[
            span(1, "CreateBuffAction", buffs=[dict(buffId="b", assignBlackboard=True, assignItems=[binding])]),
            span(2, "GetTargetBuffBBAdvanced", desiredKey="count", blackboardKey="stored"),
            span(3, "ModifyDynamicBlackboard", key="n", directValue=True, value=operand),
            span(4, "SimpleCalcBBAction", key="scale", operation="Multiply", value2=operand),
        ])), "skill")
        write, read, copy, calc = data["stateOps"]
        self.assertEqual(write["buffs"][0]["assignItems"], [binding])
        self.assertEqual(read["desiredKey"], binding["targetKey"])
        self.assertEqual(read["blackboardKey"], calc["value2"]["blackboardKey"])
        self.assertEqual(copy["value"], operand)
        self.assertEqual(calc["operation"], "Multiply")

    def test_missing_cache_not_counted_as_inspected(self):
        self.files["SkillData/y.json"] = None
        result = audit(self.source, self.catalog, self.profile)
        self.assertEqual(result["skill/y"]["status"], "notCachedOrStale")
        self.assertTrue(all(c.kwargs["cached_only"] for c in self.source.read.call_args_list))

    def test_bad_reference_or_wrong_identity(self):
        with self.assertRaises(ValueError):
            audit(self.source, self.catalog, self.profile, requested=["skill/unknown"])
        self.files["SkillData/x.json"]["skillId"] = "y"
        with self.assertRaisesRegex(ValueError, "ID mismatch"):
            audit(self.source, self.catalog, self.profile)

    def test_dynamic_buff_and_listener(self):
        actor = dict(buffs=[dict(buffId="ignored", readIdFromBlackboard=True)],
                     abilityEventAction=[dict(abilityEvent="OnAfterSkillApplyCost",
                                              actions=[{"$type": "Beyond.Gameplay.Core.CheckSkillType+Data"}])])
        result = describe(actor, "buff")
        self.assertEqual(result["buffReferences"], [])
        self.assertEqual(result["listeners"][0]["types"], ["CheckSkillType"])

    def test_nested_and_list_ids_do_not_break_recursion(self):
        raw = dict(buffId=dict(buffId="a"), buffIdList=["b", "a", ""],
                   buffIds=[dict(buffId="c")], targetBuffId="d")
        self.assertEqual(describe(raw, "buff")["buffReferences"], ["a", "b", "c", "d"])

    def test_reach_deduplicates_cycles_and_counts_assets_separately(self):
        action = {"$type": "Beyond.Gameplay.Core.EffectAction+Data", "isEnable": True}
        self.files["BuffData/b.json"]["nested"].extend([action, action])
        self.files["SkillData/y.json"]["buffs"] = [dict(buffId="b")]
        result = audit(self.source, self.catalog, self.profile)
        self.assertEqual(result["coverage"]["actions"], [
            dict(type="EffectAction", occurrences=2, skills=0, buffs=1, reachableSkills=2)])

    def test_conditional_extraction_rejects_mixed_or_guarded_branches(self):
        test = {"$type": "Beyond.Gameplay.Core.Conditions.CheckMainCharacterCondition+Data",
                "isEnable": True, "checkTarget": {"targetSource": "Owner"}}
        def branch(conditions):
            return span(6, "IfElseAction", conditionAction=dict(actionData=conditions),
                        succeedActions=dict(actionData=[]), failActions=dict(actionData=[]))
        spans = [branch([test]), branch([test, test]), branch([test])]
        spans[2]["_sequenceActionData"]["onlyExecuteWhenSourceIsGuard"] = True
        rows = describe(dict(actionGroupData=dict(timelineActions=spans)), "skill")["branches"]
        self.assertEqual([b["test"] for b in rows], [dict(op="main", role="Owner"), None, None])

    def test_resource_keys_and_execution_gates_survive(self):
        row = span(2, "ObtainCostAction", costValue={"useBlackboardKey": True, "blackboardKey": "usp"})
        row["_sequenceActionData"]["onlyExecuteWhenSourceIsMainChar"] = True
        event = describe(dict(timelineActions=[row]), "buff")["events"][0]
        self.assertTrue(event["onlyExecuteWhenSourceIsMainChar"])
        self.assertEqual(event["costValue"]["blackboardKey"], "usp")
