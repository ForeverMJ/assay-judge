#!/bin/bash
# Differential judge on well-formed audio files: judge.sh CANDIDATE.so [CASES]
set -eu
here=$(cd "$(dirname "$0")" && pwd); work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
cp "$1" "$work/candidate.so"
gcc -O1 -w -I"$BASELINES/alaw/original" "$here/probe.c" "$BASELINES/alaw/original.so" -lm -o "$work/reference"
gcc -O1 -w -I"$BASELINES/alaw/original" "$here/probe.c" "$work/candidate.so" -lm -o "$work/candidate"
python3 "$here/fuzz.py" "$work/reference" "$work/candidate" "$work/out" --valid --judge --cases "${2:-4000}"
