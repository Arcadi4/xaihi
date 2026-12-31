"""Compile local, inspectable skill facts. No cast order or battle-state inference."""
import json
import re
import tomllib
from pathlib import Path


def check_entry(row):
    """Overrides are data, never regexes or executable instructions."""
    def strings(value):
        return isinstance(value, list) and all(isinstance(x, str) and x.strip() for x in value)
    if not isinstance(row, dict) or not all(isinstance(row.get(k), str) and row[k].strip()
                                            for k in ("id", "source", "description")):
        raise ValueError("mechanism fact needs id, source and original description")
    if (row.keys() - {"id", "conditionId", "source", "description", "events", "outputs"}
            or not isinstance(row.get("conditionId", ""), str)
            or not ("events" in row or "outputs" in row)):
        raise ValueError("invalid mechanism fact fields")
    required = {"apply", "enter", "consume", "absorb", "joint"}
    if not all(isinstance(row.get(k, []), list) for k in ("events", "outputs")):
        raise ValueError("mechanism events and outputs must be lists")
    for e in row.get("events", []):
        if (not isinstance(e, dict) or e.keys() - {"event", "state", "needs", "absent", "gate", "stacks"}
                or e.get("event") not in required | {"heavy", "execute", "otherComboDamage", "burst",
                                                    "attacked", "depleted", "full", "stagger", "breakpoint"}
                or (e["event"] in required) != bool(e.get("state"))
                or any(not strings(e.get(k, [])) for k in ("state", "needs", "absent"))
                or any(not isinstance(e.get(k, ""), str) for k in ("gate", "stacks"))):
            raise ValueError("invalid mechanism event")
    for e in row.get("outputs", []):
        if (not isinstance(e, dict) or e.keys() - {"event", "state", "conditional", "random", "delayed", "seconds"}
                or e.get("event") not in {"apply", "consume", "absorb", "damage", "burst", "heal"}
                or not strings([e.get("state")])
                or any(type(e.get(k, False)) is not bool for k in ("conditional", "random", "delayed"))
                or not re.fullmatch(r"[0-9]+(?:\.[0-9]+)?", e.get("seconds", "0"))):
            raise ValueError("invalid mechanism output")


def relation_rules(cache=None, version=None, rank=None):
    # The CLI embeds the same production files; a source checkout is not required.
    rules = tomllib.loads(RELATION_TOML if "RELATION_TOML" in globals() else
                          Path(__file__).with_suffix(".toml").read_text(encoding="utf-8"))
    rules["entries"] = {}
    rules["used"] = set()
    path = cache / "mechanism-facts.json" if cache else None
    if path and path.is_file():
        doc = json.loads(path.read_bytes())
        if doc.get("version") != version or doc.get("rank") != rank:
            raise ValueError("mechanism-facts.json version or rank mismatch")
        for name, members in doc.get("families", {}).items():
            if not name or not isinstance(members, list) or not all(isinstance(x, str) and x for x in members):
                raise ValueError("invalid mechanism family")
            rules["families"].setdefault(name, []).extend(members)
        for row in doc.get("entries", []):
            check_entry(row)
            key = (row["id"], row.get("conditionId", ""))
            if key in rules["entries"] or not row.get("source"):
                raise ValueError(f"duplicate or unsourced mechanism fact: {key}")
            rules["entries"][key] = row
    return rules


def conditions(text, terms, rules):
    # Only move an explicit global guard. In particular, keep a guard on the
    # second alternative from silently constraining the first alternative.
    gate = re.match(r"^(在[^，]+的情况下|[^，]+期间)，", text)
    if gate:
        text = text[gate.end():]
    for pattern, events in rules["triggers"].items():
        m = re.fullmatch(pattern, text.removeprefix("当"))
        if not m:
            continue
        fields = {k: v for k, v in m.groupdict().items() if v}
        if gate:
            fields["gate"] = gate[1]
        for key in ("state", "needs", "absent"):
            if key in fields:
                fields[key] = re.split("和" if "joint" in events else "或|、", fields[key])
                if not all(word in terms for word in fields[key]):
                    return []
        return [dict(event=event, **{k: v for k, v in fields.items()
                                     if k != "state" or event != "burst"}) for event in events]
    return []


def outputs(body, rules, stats):
    raw = body["description"].encode()
    # Offsets always refer to the original, unexpanded UTF-8. Never turn a
    # mention inside a trigger or a negated application into an effect.
    start = len(raw.split("可以发动。".encode())[0]) if body.get("trigger") else 0
    for term in body["terms"]:
        offset, word, tag = term["offset"], term["text"], term["tag"]
        if offset < start or not raw[offset:].startswith(word.encode()):
            continue
        before = raw[start:offset].decode()
        prefix = re.split("[。，、：\\n]", before)[-1]
        filters = rules["filters"]
        after = raw[offset+len(word.encode()):].decode()
        if re.search(filters["negative"], prefix) or re.search(filters["reference"], after):
            continue
        if prefix.endswith("被施加") or prefix.endswith("处于"):
            continue
        event = None
        patterns = rules["outputs"]
        if tag == "@ba.key" and ((prefix.endswith("扔出") and after.startswith("，将其黏附在目标"))
                                 or prefix.endswith(("召唤", "施加长时间"))):
            event = "apply"
        elif tag.startswith("@ba.") and word.endswith("伤害") and re.search(patterns["damage"], prefix):
            event = "damage"
        elif tag == "@ba.heal" and re.search(patterns["heal"], prefix):
            event = "heal"
        elif tag.startswith("#ba.") and (tag not in filters["ignore"] or re.search(patterns["consume"], prefix)):
            if word.endswith("爆发") and re.search(patterns["burst"], prefix):
                event = "burst"
            elif re.search(patterns["consume"], prefix):
                event = "consume"
            elif re.search(patterns["apply"], prefix):
                event = "apply"
        if not event:
            continue
        entry = dict(event=event, state=word, offset=offset)
        prior = re.split("[。\\n]", before)[-1]
        if re.search(filters["condition"], prior) or len(stats) > 1 or "不再施加" + word in body["description"]:
            entry["conditional"] = True
        if "随机开出" in before and re.match("[^：。]+：", before.splitlines()[-1]):
            entry["random"] = True
        if re.search("概率|几率|随机", prior):
            entry["random"] = True
        if "延迟" in prior:
            entry["delayed"] = True
        if event == "consume" and re.search("全部|所有", prefix) and word in rules["families"]:
            # Only when a member really was present and consumed.
            entry["conditional"] = True
            entry["consumes"] = rules["families"][word]
        if event == "apply":
            durations = {str(p["value"]) for st in stats if st for p in st["parameters"]
                         if p["name"] in (word+"时长（秒）", word+"持续时间（秒）")
                         and p["conditionId"] == body.get("conditionId", "")}
            if len(durations) == 1 and len(stats) == 1:
                entry["seconds"] = next(iter(durations))
        yield entry


def facts(body, skill, rules, combo):
    mode = body.get("conditionId", "")
    record = dict(mode=mode, origin="description", events=[], outputs=[])
    raw = body["description"].encode()
    boundary = len(raw.split("可以发动。".encode())[0])
    terms = {t["text"] for t in body["terms"] if t["offset"] < boundary}
    trigger = body.get("trigger", "")
    if combo:
        record["trigger"] = trigger
        record["events"] = conditions(trigger, terms, rules)
    if not combo or trigger:
        record["outputs"] = list(outputs(body, rules, skill["stats"]))
    matches = [rules["entries"][key, mode] for key in skill["ids"] if (key, mode) in rules["entries"]]
    if matches:
        if len(matches) != 1:
            raise ValueError("only one mechanism fact per group and mode")
        row, = matches
        rules["used"].add((row["id"], mode))
        if row.get("description") != body["description"] or row["id"] != skill["ids"][0]:
            raise ValueError(f"stale mechanism fact: {row['id']}")
        if "events" in row and not combo:
            raise ValueError("only combo triggers can be replaced")
        record.update(origin=row["source"], events=row.get("events", record["events"]),
                      outputs=[dict(x) for x in row.get("outputs", record["outputs"])])
    for item in record["outputs"]:
        item["families"] = [name for name, members in rules["families"].items()
                            if item.get("state") in members]
    return record


def attack_sequence(ids, lookup):
    """Only follow a unique, timed Attack route within the upstream group."""
    if not ids:
        return []
    current, offset, seen, steps = ids[0], 0, set(), []
    while current not in seen:
        seen.add(current)
        events = lookup(current)
        if events is None:
            break
        steps.append(dict(id=current, offset=offset))
        # Cache mappings identify the next input, not its usable time by themselves.
        routes = [(span, mapping["skillId"]) for span in events if span["action"] == "ComboCacheAction"
                  for mapping in span.get("mappingDataList", []) if mapping.get("cmdType") == "Attack"
                  and mapping.get("skillId")]
        if len(routes) != 1:
            break
        cache, target = routes[0]
        permits = [e for e in events if e["action"] == "AllowNextSkillAction"
                   and target in e.get("allowedSkillIdList", [])]
        if target in seen or target not in ids or len(permits) != 1:
            break
        permit, = permits
        if any(e.get("onlyExecuteWhenSourceIsGuard") or e.get("onlyExecuteWhenSourceIsMainChar")
               for e in (cache, permit)):
            break
        if any(type(e.get(k)) is not int for e in (cache, permit) for k in ("start", "end")):
            break
        start, end = max(cache["start"], permit["start"]), min(cache["end"], permit["end"])
        if not 0 <= start < end or end <= 1:
            break
        # Candidate midpoint only. Playback must still confirm cast and branch.
        offset += (start + end) // 2
        steps[-1]["nextWindow"] = [start, end]
        current = target
    return steps


def attach_timing(operators, lookup, revision):
    """Preserve branch identity, not inferred hit times. Missing assets stay unknown."""
    for row in operators.values():
        for skill in row["skills"]:
            assets = {key: lookup(key) or {} for key in skill["ids"]}
            # Natural lifetime and transitions are separate from damage events.
            motion = {key: dict(durationFrame=data.get("durationFrame"),
                                events=[e for e in data["events"] if e["action"] in
                                        ("ComboCacheAction", "AllowNextSkillAction")])
                      for key, data in assets.items() if "events" in data}
            if motion:
                skill["motionById"] = motion
            if skill["type"] == 0:
                steps = attack_sequence(skill["ids"], lambda key: assets[key].get("events"))
                if steps:
                    skill["basicSequence"] = dict(sharedRevision=revision, steps=steps)
                continue
            if "facts" not in skill:
                continue
            timing, operations = {}, {}
            for key in skill["ids"]:
                data = assets[key]
                if "events" not in data:
                    continue
                operations[key] = data["stateOps"]
                timing[key] = [e for e in data["events"] if e["action"] in
                               ("DamageAction", "LaunchProjectile", "ObtainCostAction")]
            if timing:
                skill["timing"] = dict(sharedRevision=revision, byId=timing,
                                       stateOpsById=operations, evidenceOnly=True)
