#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
bin=${XAIHI_LAB_BIN:-target/lab/release/xaihi}
lab=fixtures/challenge
if [[ ${1:-} == --stage ]]; then
    dir=$(mktemp -d)
    cp -r "$lab/input" "$dir/"
    cp "$bin" "$dir/xaihi"
    cp skills/xaihi/SKILL.md skills/xaihi/rotation.md skills/xaihi/lab.md "$dir/"
    echo "$dir"
    exit
fi
answers=${1:-$lab/answers}
for case in daily sprint contract; do
    axis="$answers/$case.xai"
    gap=4 deadline=27 gear=ring,cell
    if [[ $case == sprint ]]; then gap=1 deadline=15; fi
    if [[ $case == contract ]]; then gear=ring; fi
    args=(--axis "$axis" --gear "$gear" --min-gap "$gap" --deadline "$deadline"
          --actions M,C,E,U --min-combos 2 --require burst --max-inputs 5 --max-switches 0)
    cli=("$bin" --pack-dir "$lab/input")
    report=$("${cli[@]}" evaluate "${args[@]}")
    echo "$report"
    grep -Fq 'frames=40 fps=30 initial-sp=0 energy=[0, 0, 0, 0]' <<< "$report"
    grep -Eq ' PASS A=[^ ]+ B=[^ ]+ C=[^ ]+ D=[^ ]+ switches=' <<< "$report"
    grep -Eq '^U[[:space:]].*[[:space:]]id=burst([[:space:]]|$)' "$axis"
    if [[ $case == daily ]]; then
        report=$("${cli[@]}" analyze "${args[@]}" --cycles 3)
        grep -Fq 'constraints cycle=3 PASS' <<< "$report"
    elif [[ $case == sprint ]]; then
        report=$("${cli[@]}" analyze --axis "$axis" --effects --focus burst)
        grep -Eq 'coverage [A-D] glow hits=([1-9][0-9]*)/\1$' <<< "$report"
    fi
done
echo 'Three rotations passed. Review player explanations and inventory conflict separately.'
