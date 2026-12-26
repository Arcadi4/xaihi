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


def timeline(rows):
    events, other = [], Counter()
    for span in rows:
        seq = span.get("_sequenceActionData") or {}
        for action in seq.get("actionData", []):
            if not action.get("isEnable", False):
                continue
            kind = action_type(action)
            if kind not in FIELDS:
                other[kind or "unknown"] += 1
                continue
            event = dict(start=span["_startFrame"], end=span["_endFrame"], action=kind,
                         **subset(action, FIELDS[kind]))
            for gate in ("onlyExecuteWhenSourceIsMainChar", "onlyExecuteWhenSourceIsGuard"):
                if seq.get(gate):
                    event[gate] = True
            if kind == "DamageAction":
                event["units"] = [subset(unit, ("damageType", "damageAttributeType", "onlyEnableForMainChar"))
                                  for unit in action.get("damageUnits", [])]
            events.append(event)
    return sorted(events, key=lambda e: e["start"]), dict(other)
