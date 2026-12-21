"""Map reviewed segment references only. No inference of hits from animations."""
import json
import math
import tomllib

GROUP = {"M": 0, "C": 1, "U": 2, "E": 3}


def number(value):
    if type(value) not in (float, int) or not math.isfinite(value) or value < 0:
        raise ValueError(f"invalid skill value {value!r}")
    return value


def patch_at(patches, skill, rank):
    rows = [r for r in patches[skill]["SkillPatchDataBundle"]
            if r["level"] == rank and r["skillId"] == skill]
    if len(rows) != 1:
        raise ValueError(f"{skill}: expected one rank {rank} patch")
    return rows[0]


def bind(action, segment, patch, fps):
    values = {v["key"]: v["value"] for v in patch["blackboard"]}
    if len(values) != len(patch["blackboard"]):
        raise ValueError("ambiguous blackboard")
    for hit in segment["hits"]:
        hit["coeff"] = float(number(values["atk_scale"]))
        if "poise" in values:
            hit["poise"] = float(number(values["poise"]))
    frames = number(patch["coolDown"]) * fps
    if not float(frames).is_integer():
        raise ValueError("fractional cooldown frame needs review")
    action["cooldown_frames"] = int(frames)
    cost = number(patch["costValue"])
    if action["code"] == "C" and patch["costType"] == 1 and float(cost).is_integer():
        action["cost_sp"] = int(cost)
    elif action["code"] == "U" and patch["costType"] == 0:
        action["cost_energy"] = float(cost)
    elif cost or action.get("cost_sp") or action.get("cost_energy"):
        raise ValueError("unmapped action cost")


def convert(source, profile, path, growth, patches, names):
    pack = tomllib.loads((path.parent / profile["template"]).read_text())
    evidence = {}
    for op in pack["operators"]:
        spec = profile["operators"][op["id"]]
        actor = growth[spec["id"]]
        op["name"] = names(actor["name"])
        op["rarity"] = actor["rarity"]
        for action in op["actions"]:
            code = action["code"]
            ids = spec[code]
            allowed = {s for group in actor["skillGroupMap"].values()
                       if group["skillGroupType"] == GROUP[code] for s in group["skillIdList"]}
            for skill, segment in zip(ids, action["segments"], strict=True):
                if skill not in allowed:
                    raise ValueError(f"{skill} outside {op['id']} {code} group")
                patch = patch_at(patches, skill, profile["rank"])
                raw = source.read(f"SkillData/{skill}.json", asset=True)
                if raw["skillId"] != skill:
                    raise ValueError(f"wrong SkillData for {skill}")
                if len(ids) > 1 and (patch["coolDown"] or patch["costValue"]):
                    raise ValueError("multi-segment cost or cooldown needs review")
                bind(action, segment, patch, pack["fps"])
                evidence[skill] = dict(durationFrame=raw["durationFrame"],
                                       exclusiveFrame=raw["exclusiveFrame"],
                                       timelineActions=len(raw["actionGroupData"]["timelineActions"]),
                                       patch=patch)
        for buff in spec.get("buffs", []):
            raw = source.read(f"BuffData/{buff}.json", asset=True)
            if raw["id"] != buff:
                raise ValueError(f"wrong BuffData for {buff}")
            evidence[buff] = {"modeled": False, "duration": raw["duration"]}
    pack["provenance"][:0] = [
        f"AKEData TableCfg {source.version}, rank {profile['rank']}, shared index {source.revision}",
        "AKE: names, rarity, per-hit atk_scale, available poise, costs and cooldowns.",
        "Template assumptions below: attack, hit count/timing, triggers and resource gains. Shared SkillData/BuffData audited only.",
    ]
    return pack, evidence


def literal(v):
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{json.dumps(k)} = {literal(x)}" for k,x in v.items()) + " }"
    if isinstance(v, list):
        return "[" + ", ".join(map(literal, v)) + "]"
    if isinstance(v, str) and "\x7f" in v:
        raise ValueError("invalid control character")
    return json.dumps(v, ensure_ascii=False, allow_nan=False)


def encode(pack):
    text = "".join(f"{json.dumps(k)} = {literal(v)}\n" for k,v in pack.items())
    if tomllib.loads(text) != pack:
        raise ValueError("pack serialization mismatch")
    return text.encode()
