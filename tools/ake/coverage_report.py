"""Inventory configured types. Counts measure static reach, not combat outcomes."""
from collections import Counter, defaultdict


def inventory(raw):
    by_group = defaultdict(Counter)

    def visit(value, condition=False):
        if isinstance(value, list):
            for item in value:
                visit(item, condition)
        elif isinstance(value, dict):
            if "$type" in value:
                full = value["$type"].split(",", 1)[0].removeprefix("Beyond.Gameplay.Core.")
                name = full.split("+", 1)[0]
                if condition or name.startswith(("Condition.", "Conditions.")):
                    by_group["conditions"][name] += 1
                elif "isEnable" in value:
                    by_group["actions"][name] += 1
                else:
                    by_group["auxiliary"][full] += 1
                condition = False
            for key, item in value.items():
                if isinstance(item, (dict, list)):
                    visit(item, condition or key in ("conditionAction", "conditions", "conditionData"))

    visit(raw)
    return dict(by_group)


def coverage(records):
    """Propagate distinct entry skills through static buff links, including cycles."""
    reachable = defaultdict(set)
    for root, row in records.items():
        if not root.startswith("skill/") or row["status"] != "inspected":
            continue
        pending = [root]
        while pending:
            key = pending.pop()
            if root in reachable[key]:
                continue
            reachable[key].add(root)
            pending.extend("buff/" + ref for ref in records[key].get("buffReferences", []))

    groups = defaultdict(dict)
    for key, row in records.items():
        for group, counts in row.get("types", {}).items():
            for name, n in counts.items():
                info = groups[group].setdefault(name, dict(occurrences=0, skills=0, buffs=0, reach=set()))
                info["occurrences"] += n
                info["skills" if key.startswith("skill/") else "buffs"] += 1
                info["reach"].update(reachable[key])
    result = {"evidenceOnly": True}
    for group, entries in groups.items():
        for info in entries.values():
            info["reachableSkills"] = len(info.pop("reach"))
        result[group] = sorted((dict(type=name, **info) for name, info in entries.items()),
                               key=lambda r: (-r["reachableSkills"], -r["skills"], r["type"]))
    return result
