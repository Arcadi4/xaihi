"""Compile simple timeline branch tests, without running either arm."""


def enabled(sequence, name):
    return [name(a) for a in sequence.get("actionData", []) if a.get("isEnable")]


def operand(raw):
    if raw.get("useBlackboardKey") is True:
        return {"key": raw.get("blackboardKey")}
    if raw.get("useBlackboardKey") is False:
        return {"value": raw.get("value")}
    return {}


def predicate(sequence, name):
    tests = sequence.get("actionData", [])
    if len(tests) != 1 or not tests[0].get("isEnable"):
        return None
    test = tests[0]
    kind = name(test)
    if kind == "Conditions.CheckMainCharacterCondition":
        role = test.get("checkTarget", {}).get("targetSource")
        if role in ("Source", "Owner"):
            return dict(op="main", role=role)
    if kind == "Conditions.CheckEntityNum":
        # Count is the result of this particular selector, not the global enemy count.
        return dict(op="count", compare=test["compareType"], minimum=test["minNum"])
    if kind == "CompareFloat":
        return dict(op="float", compare=test["compare"], left=operand(test["valueA"]),
                    right=operand(test["valueB"]))
    return None


def gated(sequence):
    return sequence.get("onlyExecuteWhenSourceIsMainChar") or sequence.get("onlyExecuteWhenSourceIsGuard")


def branches(spans, name):
    result = []
    for i, span in enumerate(spans):
        seq = span.get("_sequenceActionData") or {}
        for j, action in enumerate(seq.get("actionData", [])):
            if name(action) != "IfElseAction" or not action.get("isEnable"):
                continue
            cond = action["conditionAction"]
            yes, no = action["succeedActions"], action["failActions"]
            expr = None if any(map(gated, (seq, cond, yes, no))) else predicate(cond, name)
            result.append(dict(id=f"{i}:{j}", frame=span["_startFrame"], test=expr,
                               conditions=enabled(cond, name), yes=enabled(yes, name),
                               no=enabled(no, name)))
    return result
