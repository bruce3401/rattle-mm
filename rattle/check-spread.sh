#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
tools=../rattle-arm64/rattle/tools/macos-arm64
if [ ! -f "$tools/spread.rt" ] || ! /usr/bin/python3 "$tools/compile.py" --help | grep -q -e '--leaf'; then
    echo 'Spread check requires ../rattle-arm64 with --leaf support and spread.rt.' >&2
    exit 1
fi

work=$(mktemp -d rattle/.spread.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
/usr/bin/python3 "$tools/compile.py" --leaf spread "$tools/spread.rt" -o "$work/spread.o"
rustc --edition=2021 --crate-name rattle_mm --crate-type=rlib src/lib.rs --out-dir "$work"
rustc --edition=2021 rattle/check_spread.rs --extern rattle_mm="$work/librattle_mm.rlib" \
    -C link-arg="$work/spread.o" -o "$work/check-spread"
"$work/check-spread"
