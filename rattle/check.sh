#!/bin/sh
# The experimental backend returns one byte through the process exit status.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d "${TMPDIR:-/tmp}/rattle-mm.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
/usr/bin/python3 ../rattle-arm64/rattle/tools/macos-arm64/compile.py \
    rattle/weighted_mid.rt -o "$work/weighted_mid"
rc=0
"$work/weighted_mid" || rc=$?
# Cross-check the offset implementation against the direct cross products.
expected=$((25 * 3 + 20 * 2))
if [ "$rc" -ne "$expected" ]; then
    echo "weighted numerator: got $rc, expected $expected" >&2
    exit 1
fi
echo "Rattle ARM64: weighted mid = $rc / 5 ticks"
