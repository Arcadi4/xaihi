"""Map reviewed segment references only. No inference of hits from animations."""
import json
import math
import tomllib

from branches import gated
from mechanics import action_type, objects
from source import group_ids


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


def single_segment(raw, hit, fps, patch):
    """Opt-in timing proxy for a reviewed direct hit, never a client hit guarantee."""
    group = raw["actionGroupData"]
    error = f"{raw['skillId']}: single_hit requires a direct atk_scale/poise hit at 30 fps, use explicit segments"
    # Count nested actions too. Only a top-level damage action has usable timing.
    actions = [a for a in objects(group) if a.get("isEnable")
               and action_type(a) in ("DamageAction", "LaunchProjectile")]
    if len(actions) != 1 or action_type(actions[0]) != "DamageAction":
        raise ValueError(error)
    damage = actions[0]
    for span in group["timelineActions"]:
        seq = span.get("_sequenceActionData") or {}
        if any(a is damage for a in seq.get("actionData", [])) and not gated(seq):
            break
    else:
        raise ValueError(error)
    start, duration = span["_startFrame"], raw["exclusiveFrame"]
    if (fps != 30 or type(start) is not int or type(duration) is not int or not 0 <= start < duration
            or not isinstance(hit, dict) or {"at", "coeff", "poise"} & hit.keys()):
        raise ValueError(error)
    units = damage["damageUnits"]
    by_type = {u["damageAttributeType"]: u for u in units}
    if len(units) != 2 or by_type.keys() != {"Hp", "Poise"} or any(u.get("onlyEnableForMainChar") for u in units):
        raise ValueError(error)
    hp = by_type["Hp"]
    poise = by_type["Poise"].get("poiseCalculation", {})
    keys = {v["key"] for v in patch["blackboard"]}
    for ref, key in [(hp.get("atkCalculation", hp).get("atkScale", {}), "atk_scale"),
                     (poise.get("value", {}), "poise")]:
        if not ref.get("useBlackboardKey") or ref.get("blackboardKey") != key or key not in keys:
            raise ValueError(error)
    if poise.get("applyScale"):
        raise ValueError(error)
    return dict(duration=duration, hits=[dict(hit, at=start)])


def convert(source, profile, pack, growth, patches, names):
    evidence = {}
    for op in pack["operators"]:
        spec = profile["operators"][op["id"]]
        actor = growth[spec["id"]]
        op["name"] = names(actor["name"])
        op["rarity"] = actor["rarity"]
        for action in op["actions"]:
            code = action["code"]
            ids = spec[code]
            allowed = group_ids(actor, code)
            if "single_hit" in action:
                if len(ids) != 1 or "segments" in action:
                    raise ValueError(f"{op['id']}.{code}: single_hit conflicts with multiple skills or segments")
                action["segments"] = [{}]
            for skill, segment in zip(ids, action["segments"], strict=True):
                if skill not in allowed:
                    raise ValueError(f"{skill} outside {op['id']} {code} group")
                patch = patch_at(patches, skill, profile["rank"])
                raw = source.read(f"SkillData/{skill}.json", asset=True)
                if raw["skillId"] != skill:
                    raise ValueError(f"wrong SkillData for {skill}")
                if len(ids) > 1 and (patch["coolDown"] or patch["costValue"]):
                    raise ValueError("multi-segment cost or cooldown needs review")
                if "single_hit" in action:
                    segment.update(single_segment(raw, action.pop("single_hit"), pack["fps"], patch))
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
        "Template assumptions below: attack, hit count/timing, triggers and resource gains. SkillData timing proxies require review. BuffData audited only.",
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
