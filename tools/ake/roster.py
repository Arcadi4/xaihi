"""Read a local team index. No network, pack loading or simulation."""
import argparse
import json
from pathlib import Path

from cards import ELEMENTS, card, cards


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


def render(index, rarities, include, compact, must=frozenset(), exclude=frozenset(),
           combo_only=False, overview=False):
    groups = constrained(index["operators"], rarities, include, must, exclude)
    if not groups:
        raise ValueError("no matching operators")
    lines = [f'本地技能说明 {index["version"]} · {len(groups)} 个名字 · 同名记录为备选，勿重复上阵。未模拟。']
    lines.append(f"SkillPatchTable 等级{index.get('rank', '?')} 各分支基础值，非整组冷却。")
    if overview:
        compact = True
        lines.append("战技与终结仅列部分字面关键词，不代表可用。选定后用 --include 名单 核对技能。")
    lines.append("名单 " + "、".join(n + ("(必带)" if n in must else "") for n in groups))
    for name, variants in groups.items():
        lines.append(f"【{name}】")
        seen = {}
        for key, row in variants:
            element = ELEMENTS.get(row["charTypeId"], row["charTypeId"])
            skills = card(row, compact, combo_only, overview)
            facts = (row["rarity"], element, row["profession"], row["weaponType"], skills)
            seen.setdefault(facts, []).append(key)
        for (stars, element, role, weapon, skills), ids in seen.items():
            detail = "" if compact else f" profession={role} weaponType={weapon} {','.join(ids)}"
            lines.append(f"{stars}星 {element}{detail}")
            if skills:
                lines.append(skills)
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
    detail = parser.add_mutually_exclusive_group()
    detail.add_argument("--full", dest="compact", action="store_false")
    detail.add_argument("--compact", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--cards", action="store_true")
    parser.add_argument("--sheet", action="store_true")
    args = parser.parse_args()
    try:
        index = json.loads((args.cache / "roster.json").read_bytes())
        if args.cards:
            print(json.dumps(cards(index, args.compact, args.combo_only, args.overview, args.sheet),
                             ensure_ascii=False))
            raise SystemExit
        print(render(index, set(args.rarity), set(args.include), args.compact,
                     set(args.must), set(args.exclude), args.combo_only, args.overview))
    except (KeyError, ValueError, TypeError, OSError) as error:
        parser.error(str(error))
