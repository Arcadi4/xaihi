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


def constrained(rows, rarities, include, must, exclude):
    groups = select(rows, rarities, include)
    unknown = (must | exclude) - {r["name"] or k for k, r in rows.items()}
    if unknown:
        raise ValueError("未知干员名 " + "、".join(sorted(unknown)))
    if must & exclude:
        raise ValueError("必带与禁用冲突 " + "、".join(sorted(must & exclude)))
    if must - groups.keys():
        raise ValueError("持有范围缺少必带 " + "、".join(sorted(must - groups.keys())))
    if len(must) > 4:
        raise ValueError("必带超过四人")
    return {k: v for k, v in groups.items() if k not in exclude}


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


def render(index, rarities, include, compact, must=frozenset(), exclude=frozenset(),
           combo_only=False, overview=False):
    groups = constrained(index["operators"], rarities, include, must, exclude)
    if not groups:
        raise ValueError("no matching operators")
    lines = [f'本地技能说明 {index["version"]} · {len(groups)} 个名字 · 同名记录为备选，勿重复上阵。未模拟。']
    lines.append(f"SkillPatchTable 等级{index.get('rank', '?')} 各分支基础值，非整组冷却。")
    if overview:
        compact = True
        lines.append("战技与终结仅列部分字面关键词，不代表可用。选定后用 --include 名单 --compact 查原文。")
    lines.append("名单 " + "、".join(n + ("(必带)" if n in must else "") for n in groups))
    for name, variants in groups.items():
        lines.append(f"【{name}】")
        seen = {}
        for key, row in variants:
            element = ELEMENTS.get(row["charTypeId"], row["charTypeId"])
            skills = []
            for skill in row["skills"]:
                kind = skill["type"]
                if (compact and kind == 0) or (combo_only and kind != 3):
                    continue
                detail = describe(skill, compact, overview)
                if detail:
                    skills.append(detail)
            facts = (row["rarity"], element, row["profession"], row["weaponType"], tuple(skills))
            seen.setdefault(facts, []).append(key)
        for (stars, element, role, weapon, skills), ids in seen.items():
            detail = "" if compact else f" profession={role} weaponType={weapon} {','.join(ids)}"
            lines.append(f"{stars}星 {element}{detail}")
            lines.extend(skills)
    return "\n".join(lines)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--cache", type=Path, default=Path(".xaihi/ake"))
    parser.add_argument("--rarity", type=int, action="append", default=[])
    parser.add_argument("--include", action="append", default=[])
    parser.add_argument("--must", action="append", default=[])
    parser.add_argument("--exclude", action="append", default=[])
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--overview", action="store_true")
    mode.add_argument("--combo-only", action="store_true")
    parser.add_argument("--compact", action="store_true")
    parser.add_argument("--cards", action="store_true")
    parser.add_argument("--sheet", action="store_true")
    args = parser.parse_args()
    try:
        index = json.loads((args.cache / "roster.json").read_bytes())
        if args.cards:
            cards = [dict(id=k, name=r["name"] or k, stars=r["rarity"],
                          element=ELEMENTS.get(r["charTypeId"], r["charTypeId"]),
                          profession=r["profession"], weapon=r["weaponType"],
                          skills=json.dumps(r["skills"], ensure_ascii=False) if args.sheet else
                                 card(r, args.compact or args.overview, args.combo_only, args.overview))
                     for k, r in index["operators"].items()]
            print(json.dumps(dict(version=index["version"], rank=index.get("rank"), cards=cards,
                                  gear=index.get("gear", []) if args.sheet else []),
                             ensure_ascii=False))
            raise SystemExit
        print(render(index, set(args.rarity), set(args.include), args.compact,
                     set(args.must), set(args.exclude), args.combo_only, args.overview))
    except (KeyError, ValueError, TypeError, OSError) as error:
        parser.error(str(error))
