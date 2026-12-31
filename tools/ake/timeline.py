"""Read explicitly enabled upstream timeline operations without simulating them."""
from collections import Counter


def action_type(row):
    return row.get("$type", "").split(",", 1)[0].split("+", 1)[0].removeprefix("Beyond.Gameplay.Core.")


def subset(row, fields):
    return {key: row[key] for key in fields if key in row}


# These are source operations. Even a DamageAction can miss or be conditional.
FIELDS = {
    "LaunchProjectile": ("projectileId", "syncTimeScale"),
    "TimeDilationAction": ("layer", "useCurveKey", "curveKey", "useTimeScaleForSkillCdTick"),
    "UltimateTimeAction": ("timeScale",),
    "CreateBuffAction": ("buffs",),
    "DamageAction": (),
    "AllowNextSkillAction": ("allowedSkillIdList",),
    "ComboCacheAction": ("mappingDataList",),
    "ObtainCostAction": ("costType", "costValue", "coefficient", "isPercentValue",
                         "atbSourceType", "atbGainMethod", "atbOnlyMainChar", "ignoreUspGainScalar"),
}


GATES = ("onlyExecuteWhenSourceIsMainChar", "onlyExecuteWhenSourceIsGuard")
# Preserve the native operation and selector. "Finish" does not imply consumption.
STATE_TARGETS = {
    "CheckBuffStackNumAdvanced": "checkTarget",
    "SaveBuffStackNumAdvanced": "checkTarget",
    "GetTargetBuffBBAdvanced": "targetSettings",
    "FinishBuffAdvanced": "buffOwner",
    "CreateBuffAction": "targetSettings",
    "SimpleCalcBBAction": None,
    "ModifyDynamicBlackboard": "calculationTarget",
}


def buff_write(buff):
    item = subset(buff, ("buffIdKey",) if buff.get("readIdFromBlackboard") else ("buffId",))
    if buff.get("assignBlackboard"):
        item["assignItems"] = buff.get("assignItems", [])
    return item


def state_ops(seq, path, gates=()):
    """Static paths through enabled IfElse arms. Never promote them to timeline hits."""
    gates += tuple(g for g in GATES if seq.get(g) and g not in gates)
    for index, action in enumerate(seq.get("actionData", [])):
        if action.get("isEnable") is not True:
            continue
        kind = action_type(action)
        here = [*path, index]
        if kind == "IfElseAction":
            for arm in ("conditionAction", "succeedActions", "failActions"):
                yield from state_ops(action.get(arm) or {}, [*here, arm], gates)
        if kind not in STATE_TARGETS:
            continue
        op = dict(path=here, action=kind, gates=gates,
                  **subset(action, ("serverActionIndex", "buffSettings", "buffStackNumType",
                                    "compareType", "value", "key", "limitSkillCastId", "limitSource",
                                    "desiredKey", "blackboardKey", "operation", "value1", "value2",
                                    "finishAll", "finishLayerCnt", "isFinishedEarly", "isAbsorbed")))
        if kind == "ModifyDynamicBlackboard":
            op.update(subset(action, ("directValue",)))
            if not action.get("directValue"):
                op.pop("value", None)
                op.update(subset(action, ("calculateType",)))
        target = action.get(STATE_TARGETS[kind])
        if target and not action.get("directValue"):
            op["target"] = subset(target, ("targetSource", "targetGroupKey"))
        if kind == "CreateBuffAction":
            op["buffs"] = [buff_write(b) for b in action.get("buffs", [])]
        yield op


def timeline(rows):
    events, other = [], Counter()
    operations = []
    for index, span in enumerate(rows):
        seq = span.get("_sequenceActionData") or {}
        operations.extend(dict(start=span["_startFrame"], **op) for op in state_ops(seq, [index]))
        for action in seq.get("actionData", []):
            if not action.get("isEnable", False):
                continue
            kind = action_type(action)
            if kind not in FIELDS:
                other[kind or "unknown"] += 1
                continue
            event = dict(start=span["_startFrame"], end=span["_endFrame"], action=kind,
                         **subset(action, FIELDS[kind]))
            for gate in GATES:
                if seq.get(gate):
                    event[gate] = True
            if kind == "DamageAction":
                event["units"] = [subset(unit, ("damageType", "damageAttributeType", "onlyEnableForMainChar"))
                                  for unit in action.get("damageUnits", [])]
            events.append(event)
    return dict(events=sorted(events, key=lambda e: e["start"]), otherActions=dict(other), stateOps=operations)
