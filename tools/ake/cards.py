"""Skill cards for the embedded cache reader and the XAIP builder."""
import json
import sys
from pathlib import Path

ELEMENTS = {"Pulse": "电磁", "Physical": "物理", "Cryst": "寒冷",
            "Natural": "自然", "Fire": "灼热"}
CODES = {0: "普攻", 1: "战技", 2: "终结", 3: "连携"}


def branch_label(stat):
    if not stat:
        return "未知"
    cd, cost = stat["coolDown"], stat["costValue"]
    cooldown = f"CD{cd:g}s" if isinstance(cd, (int, float)) else "CD?"
    unit = {0: "能量", 1: "技力"}.get(stat["costType"], "消耗")
    return cooldown + (f" {unit}{cost:g}" if isinstance(cost, (int, float)) else " 消耗?")


# Literal search hints only. Never infer availability from a keyword.
HINTS = ("治疗", "回复生命", "庇护", "护盾", "格挡", "聚集", "吸引", "牵引",
         "破防", "击飞", "冻结", "倒地", "附着", "导电", "增幅", "脆弱", "返还")


def describe(skill, compact, overview):
    kind = skill["type"]
    label = CODES.get(kind, str(kind))
    desc = " ".join(skill["description"].split()) or "说明缺失"
    if overview and kind != 3:
        hints = [word for word in HINTS if word in desc]
        return label + " " + " ".join(hints) if hints else None
    ids = skill.get("ids") or ["?"]
    stats = skill.get("stats") or [None] * len(ids)
    parts = [branch_label(x) for x in stats]
    if not compact:
        parts = [f"{key} {part}" for key, part in zip(ids, parts)]
    label += "[" + "/".join(parts) + "]"
    return f"{label} {desc}" if compact else f"{label} {skill['name']} {desc}"


def card(row, compact=False, combo=False, overview=False):
    lines = []
    for skill in row["skills"]:
        if (compact and skill["type"] == 0) or (combo and skill["type"] != 3):
            continue
        text = describe(skill, compact, overview)
        if text:
            lines.append(text)
    return "\n".join(lines)


def cards(index, compact=False, combo=False, overview=False, sheet=False):
    rows = [dict(id=k, name=r["name"] or k, stars=r["rarity"],
                 element=ELEMENTS.get(r["charTypeId"], r["charTypeId"]),
                 profession=r["profession"], weapon=r["weaponType"],
                 skills=json.dumps(r["skills"], ensure_ascii=False) if sheet else
                        card(r, compact or overview, combo, overview))
            for k, r in index["operators"].items()]
    return dict(version=index["version"], rank=index.get("rank"), cards=rows,
                gear=index.get("gear", []) if sheet else [])


if __name__ == "__main__":
    # Private Python -I -c entry point. Rust owns option parsing and selection.
    try:
        index = json.loads(Path(sys.argv[1]).read_bytes())
        print(json.dumps(cards(index, **dict.fromkeys(sys.argv[2:], True)), ensure_ascii=False))
    except (KeyError, TypeError, ValueError, OSError) as e:
        sys.exit(f"invalid roster.json ({e}), run data refresh --offline")
