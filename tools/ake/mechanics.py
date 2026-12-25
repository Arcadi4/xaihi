"""Extract evidence, never executable hits, from verified AKEData assets."""
from collections import Counter, defaultdict, deque

from branches import branches
from coverage_report import coverage, inventory


def action_type(row):
    return row.get("$type", "").split(",", 1)[0].split("+", 1)[0].removeprefix("Beyond.Gameplay.Core.")


def objects(value):
    if isinstance(value, dict):
        yield value
        for child in value.values():
            yield from objects(child)
    elif isinstance(value, list):
        for child in value:
            yield from objects(child)


def buff_references(raw):
    """Include static reads as well as writes. Nested ID wrappers are visited separately."""
    refs = set()
    for row in objects(raw):
        if row.get("readIdFromBlackboard"):
            continue
        for name in ("buffId", "targetBuffId", "buffIdList", "buffIds", "smartTargetBuffIds"):
            value = row.get(name)
            for key in value if isinstance(value, list) else (value,):
                if isinstance(key, str) and key:
                    refs.add(key)
    return sorted(refs)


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


def describe(raw, kind):
    data = raw.get("actionGroupData", {}) if kind == "skill" else raw
    spans = data.get("timelineActions", [])
    events, other = timeline(spans)
    # A reference can be in an inactive branch. Never infer application from a link.
    refs = buff_references(raw)
    result = dict(events=events, otherActions=other, buffReferences=refs, types=inventory(raw))
    result["branches"] = branches(spans, action_type)
    if kind == "skill":
        result.update(subset(raw, ("durationFrame", "exclusiveFrame", "buffs", "toggleBuffs",
                                   "cardAttributeModifier")))
        result.update(subset(raw.get("castData", {}), ("startCdFrame",)))
    else:
        result.update(subset(raw, ("lifeType", "duration", "triggerInterval", "maxTriggerCnt",
                                   "stackingSettings", "attributeModifier", "damageModifier",
                                   "healModifier", "globalModifier", "atbGainModifier")))
        listeners = []
        for key in ("buffEventAction", "abilityEventAction", "igniteEventAction"):
            for listener in raw.get(key, []):
                listeners.append(dict(channel=key, event=listener.get(key.removesuffix("Action")),
                                      types=[action_type(item) for item in objects(listener) if "$type" in item]))
        result["listeners"] = listeners
    return result


def roots(catalog):
    owners = defaultdict(set)
    for key, row in catalog["operators"].items():
        for group in row["skillGroups"].values():
            for skill in group:
                owners[skill].add("operator/" + key)
    for key, row in catalog["weapons"].items():
        data = row["data"]
        for skill in [*data["weaponSkillList"], data.get("weaponPotentialSkill")]:
            if skill:
                owners[skill].add("weapon/" + key)
    for key, row in catalog["suits"].items():
        for entry in row["list"]:
            if entry["skillID"]:
                owners[entry["skillID"]].add("suit/" + key)
    return owners


def audit(source, catalog, profile, *, fetch_all=False, requested=()):
    owners = roots(catalog)
    # Required roots run first, including their transitive links. A cache-only
    # visit must not hide a later requirement to fetch the same asset.
    queue = deque()
    for ref in sorted(set(requested)):
        kind, _, key = ref.partition("/")
        if kind not in ("skill", "buff") or not key or "/" in key:
            raise ValueError(f"expected skill/ID or buff/ID: {ref}")
        if f"{kind.title()}Data/{key}.json" not in source.assets["files"]:
            raise ValueError(f"asset not indexed: {ref}")
        queue.append((kind, key, True))
    queue.extend(("skill", key, fetch_all) for key in sorted(owners))
    for spec in profile["operators"].values():
        queue.extend(("buff", key, fetch_all) for key in spec.get("buffs", []))
    records = {}
    counts = {"skill": Counter(), "buff": Counter()}
    events, unparsed = Counter(), Counter()
    while queue:
        kind, key, required = queue.popleft()
        record_id = f"{kind}/{key}"
        if record_id in records:
            continue
        asset = f"{kind.title()}Data/{key}.json"
        entry = records[record_id] = dict(asset=asset, evidenceOnly=True)
        if kind == "skill":
            entry["owners"] = sorted(owners[key])
        if asset not in source.assets["files"]:
            status = "notIndexed"
        else:
            raw = source.read(asset, asset=True, cached_only=not required)
            if raw is None:
                status = "notCachedOrStale"
            else:
                if raw.get("skillId" if kind == "skill" else "id") != key:
                    raise ValueError(f"asset ID mismatch: {asset}")
                entry.update(describe(raw, kind))
                events.update(e["action"] for e in entry["events"])
                unparsed.update(entry["otherActions"])
                for ref in reversed(entry["buffReferences"]):
                    queue.appendleft(("buff", ref, required))
                status = "inspected"
        entry["status"] = status
        counts[kind][status] += 1
    branch_counts = Counter()
    for key, entry in records.items():
        if key.startswith("skill/"):
            for branch in entry.get("branches", []):
                branch_counts[(branch["test"] or {}).get("op", "unknown")] += 1
    records["coverage"] = coverage(records)
    type_counts = {k: len(v) for k, v in records["coverage"].items() if isinstance(v, list)}
    records["summary"] = dict(typeCounts=type_counts, skillBranches=branch_counts,
                              evidenceOnly=True, version=source.version, sharedRevision=source.revision,
                              counts=counts, timelineActions=events, otherActions=unparsed)
    return records
