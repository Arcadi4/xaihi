"""Cross-check XAIP predicate previews against independently evaluated test inputs."""
import argparse
from collections import Counter
from contextlib import closing
import json
import operator
from pathlib import Path
import sqlite3
import subprocess

OPS = {"GE": operator.ge, "GT": operator.gt, "LT": operator.lt,
       "LE": operator.le, "Equals": operator.eq}


def cases(branch):
    test = branch["test"]
    if test["op"] == "main":
        for flag in (False, True):
            yield {test["role"]: flag}, flag
    elif test["op"] == "count":
        n = test["minimum"]
        for count in sorted({max(0, n - 1), n, n + 1}):
            yield {"counts": {branch["id"]: count}}, OPS[test["compare"]](count, n)
    elif test["op"] == "float":
        left, right = test["left"], test["right"]
        if "key" not in left:
            raise ValueError("fixture generator expects a variable left operand")
        limit = right.get("value", 0)
        for x in (limit - 1, limit, limit + 1):
            values = {left["key"]: x}
            if "key" in right:
                values[right["key"]] = limit
            yield {"values": values}, OPS[test["compare"]](values[left["key"]], limit)
    else:
        raise ValueError(test)


def check(cli, bundle):
    results = Counter()
    with closing(sqlite3.connect(bundle.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        rows = db.execute("SELECT id,payload FROM catalog WHERE kind='mechanics' AND id LIKE 'skill/%'")
        for key, raw in rows:
            branches = json.loads(raw).get("branches", [])
            if not branches:
                continue
            previews = {}

            def preview(facts):
                arg = json.dumps(facts, sort_keys=True)
                if arg not in previews:
                    out = subprocess.check_output([cli, "--bundle", bundle, "data", "evidence",
                                                   key, "--facts", arg])
                    previews[arg] = {b["id"]: b for b in json.loads(out)["branches"]}
                return previews[arg]

            for b in branches:
                blank = preview({})[b["id"]]
                if blank["result"] is not None or blank["actions"] is not None:
                    raise ValueError((key, b["id"], "unexpected result without facts"))
                if not b["test"]:
                    results["unsupported"] += 1
                    continue
                outcomes = set()
                for facts, expected in cases(b):
                    row = preview(facts)[b["id"]]
                    if row["result"] != expected or row["actions"] != b["yes" if expected else "no"]:
                        raise ValueError((key, b["id"], facts, row))
                    outcomes.add(expected)
                if outcomes != {True, False}:
                    raise ValueError((key, b["id"], "need both outcomes"))
                results[b["test"]["op"]] += 1
    if not results:
        raise ValueError("no skill branches found")
    print(dict(results))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--cli", default="target/release/xaihi")
    args = parser.parse_args()
    check(args.cli, args.bundle)
