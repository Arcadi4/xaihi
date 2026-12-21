"""Read a local team index. No network, pack loading or simulation."""
import argparse
import json
from pathlib import Path

ELEMENTS = {"Pulse": "电磁", "Physical": "物理", "Cryst": "寒冷",
            "Natural": "自然", "Fire": "灼热"}
CODES = {0: "普攻", 1: "战技", 2: "终结", 3: "连携"}


def select(rows, rarities, include):
    requested = set(include)
    groups = {}
    for key, row in rows.items():
        name = row["name"] or key
        if "rarity" not in row:
            raise ValueError("old roster.json: rebuild locally with data refresh --offline")
        if not (rarities or include) or row["rarity"] in rarities or key in include or name in include:
            groups.setdefault(name, []).append((key, row))
            requested.difference_update((key, name))
    if requested:
        raise ValueError("unknown roster names or IDs: " + ", ".join(sorted(requested)))
    return groups


def render(index, rarities, include, compact):
    groups = select(index["operators"], rarities, include)
    if not groups:
        raise ValueError("no matching operators")
    lines = [f'本地技能说明 {index["version"]} · {len(groups)} 个名字 · 同名记录为备选，勿重复上阵。未模拟。']
    lines.append("名单 " + "、".join(groups))
    for name, variants in groups.items():
        lines.append(f"【{name}】")
        seen = {}
        for key, row in variants:
            element = ELEMENTS.get(row["charTypeId"], row["charTypeId"])
            skills = []
            for skill in row["skills"]:
                kind = skill["type"]
                if compact and kind == 0:
                    continue
                label = CODES.get(kind, str(kind))
                desc = " ".join(skill["description"].split()) or "说明缺失"
                skills.append(f"{label} {desc}" if compact else f"{label} {skill['name']} {desc}")
            facts = (row["rarity"], element, row["profession"], row["weaponType"], tuple(skills))
            seen.setdefault(facts, []).append(key)
        for (stars, element, role, weapon, skills), ids in seen.items():
            detail = "" if compact else f" profession={role} weaponType={weapon}"
            lines.append(f"{stars}星 {element}{detail} {','.join(ids)}")
            lines.extend(skills)
    return "\n".join(lines)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", type=Path, default=Path(".xaihi/ake"))
    parser.add_argument("--rarity", type=int, action="append", default=[])
    parser.add_argument("--include", action="append", default=[])
    parser.add_argument("--compact", action="store_true")
    args = parser.parse_args()
    try:
        index = json.loads((args.cache / "roster.json").read_bytes())
        print(render(index, set(args.rarity), set(args.include), args.compact))
    except (KeyError, ValueError, TypeError, OSError) as error:
        parser.error(str(error))
