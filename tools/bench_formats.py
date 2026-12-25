"""Compare a previous release with this checkout using identical inputs and warm caches."""
import argparse
from pathlib import Path
from statistics import median
from subprocess import check_output
from tempfile import TemporaryDirectory
from time import perf_counter_ns


def compare(label, before, after, runs):
    commands = [before, after]
    if check_output(before) != check_output(after):
        raise ValueError(f"{label}: output mismatch")
    samples = [[], []]
    for n in range(runs):
        for i in (n % 2, 1 - n % 2):
            start = perf_counter_ns()
            check_output(commands[i])
            samples[i].append((perf_counter_ns() - start) / 1e6)
    a, b = map(median, samples)
    print(f"{label:18} {a:8.3f} -> {b:8.3f} ms  {a/b:.2f}x", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", help="path to the old release CLI")
    parser.add_argument("--after", default="target/release/xaihi")
    parser.add_argument("--runs", default=31, type=int)
    parser.add_argument("--generated", type=Path, default=Path("target/ake/generated"))
    args = parser.parse_args()
    old, new = [args.before], [args.after]
    bundle = new + ["--bundle", args.generated / "endfield.xaip"]
    with TemporaryDirectory() as tmp:
        long_axis = Path(tmp) / "long.xai"
        header = "xaihi 1\npack chain-lab\nend 50000\nmain A\nslot A lead\nenemy E1 dummy\n"
        commands = (f"M A at={i}" + (f" id=c{i}" if i % 2 else "") + "\n" for i in range(20000))
        long_axis.write_text(header + "".join(commands))
        for label, axis in [("short axis", "fixtures/axis/chain-ok.xai"), ("20k commands", long_axis)]:
            op = ["validate", "--axis", axis]
            compare(label, old + op, new + op, args.runs)
        op = "diff --old fixtures/axis/chain-ok.xai --new fixtures/axis/chain-miss.xai".split()
        compare("TOML diff", old + op, new + op, args.runs)
        op = "simulate --axis fixtures/axis/perlica-basic.xai".split()
        compare("TOML to XAIP", old + ["--pack-dir", args.generated / "packs"] + op,
                bundle + op, args.runs)
        op = "data roster --rarity 5 --include 小刻,管理员 --compact".split()
        compare("roster to XAIP", old + op, bundle + op, args.runs)


if __name__ == "__main__":
    main()
