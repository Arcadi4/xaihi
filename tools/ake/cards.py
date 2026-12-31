"""Skill cards for the embedded cache reader and the XAIP builder."""
import json
import os
import sys
from pathlib import Path

ELEMENTS = {"Pulse": "电磁", "Physical": "物理", "Cryst": "寒冷",
            "Natural": "自然", "Fire": "灼热"}
CODES = {0: "普攻", 1: "战技", 2: "终结", 3: "连携"}


def branch_label(stat, modes, overview):
    if not stat:
        return "未知"
    cd, cost = stat["coolDown"], stat["costValue"]
    cooldown = f"CD{cd:g}s" if isinstance(cd, (int, float)) else "CD?"
    unit = {0: "能量", 1: "技力"}.get(stat["costType"], "消耗")
    result = cooldown + (f" {unit}{cost:g}" if isinstance(cost, (int, float)) else " 消耗?")
    if not overview:
        for item in stat.get("parameters", []):
            if any(key in item["name"] for key in ("秒", "概率", "时长", "技力")):
                gate = item.get("conditionId")
                prefix = f"({modes.get(gate) or gate})" if gate else ""
                result += f" {prefix}{item['name']}={item['value']}"
    return result


# Literal search hints only. Never infer availability from a keyword.
HINTS = ("治疗", "回复生命", "庇护", "护盾", "格挡", "聚集", "吸引", "牵引",
         "破防", "击飞", "冻结", "倒地", "附着", "导电", "增幅", "脆弱", "返还")


def section(body):
    # Older snapshots only have the plain description.
    if "effects" not in body:
        return " ".join(body["description"].split())
    parts = [f"【触发】{body['trigger']}可以发动。"] if body.get("trigger") else []
    for effect in body["effects"]:
        if "choices" in effect:
            parts.append("【随机追加】" + effect["text"] + " ".join(effect["choices"]))
        else:
            prefix = "【效果】" if body.get("trigger") and len(parts) == 1 else ""
            parts.append(prefix + effect["text"])
    return " ".join(parts)


class BranchMismatch(ValueError):
    pass


def describe(skill, compact, overview):
    kind = skill["type"]
    label = CODES.get(kind, str(kind))
    modes = skill.get("modes", [])
    desc = section(skill)
    for mode in modes:
        desc += f" 【{mode['name'] or mode['conditionId']}】{mode['when']} {section(mode)}"
    desc = desc.strip() or "说明缺失"
    if overview and kind != 3:
        hints = [word for word in HINTS if word in desc]
        return label + " " + " ".join(hints) if hints else None
    ids = skill.get("ids") or ["?"]
    stats = skill.get("stats") or [None] * len(ids)
    if len(stats) != len(ids):
        raise BranchMismatch("技能 ID 与分支数值数量不符")
    names = {m["conditionId"]: m["name"] for m in modes}
    parts = [branch_label(x, names, overview) for x in stats]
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


def cards(index, compact=False, combo=False, overview=False, sheet=False, mechanics=False):
    rows = [dict(id=k, name=r["name"] or k, stars=r["rarity"],
                 element=ELEMENTS.get(r["charTypeId"], r["charTypeId"]),
                 profession=r["profession"], weapon=r["weaponType"],
                 records=json.dumps(r["skills"], ensure_ascii=False) if compact and not overview else None,
                 skills=json.dumps(r["skills"], ensure_ascii=False) if sheet or mechanics else
                        card(r, compact or overview, combo, overview))
            for k, r in index["operators"].items()]
    return dict(version=index["version"], rank=index.get("rank"), cards=rows,
                gear=index.get("gear", []) if sheet else [])


def main():
    # Rust owns option parsing and selection.
    try:
        index = json.loads(Path(sys.argv[1]).read_bytes())
        print(json.dumps(cards(index, **dict.fromkeys(sys.argv[2:], True)), ensure_ascii=False))
    except (KeyError, TypeError, ValueError, OSError) as e:
        if os.environ.get("XAIHI_DEBUG") == "1":
            raise
        if isinstance(e, BranchMismatch):
            sys.exit(f"xaihi: {e}。请运行 xaihi data refresh 重建图鉴。")
        if isinstance(e, FileNotFoundError):
            sys.exit("xaihi: 尚未初始化图鉴。请运行 xaihi init，或打开 xaihi 后按 i。")
        if isinstance(e, PermissionError):
            sys.exit("xaihi: 无法读取图鉴。请检查缓存目录的读取权限。")
        sys.exit("xaihi: 图鉴索引损坏或版本不兼容。请运行 xaihi data refresh --offline 重建。")


if __name__ == "__main__":
    main()
