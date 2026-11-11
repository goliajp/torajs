#!/bin/sh
# Run crt.obj's code on an x86-64 Mac (or under Rosetta) against fake
# kernel32 functions: argv parsing, the environment, the initializer
# order, atexit / exit, write, the math and string functions and
# __chkstk, each checked against the C library. Prints HARNESS OK.
set -eu
dir=$(cd "$(dirname "$0")" && pwd)
out=$(mktemp -d)
python3 "$dir/text_h.py" "$dir/crt.obj" > "$out/crt_text.h"
clang -arch x86_64 -O1 -I "$out" -o "$out/harness" "$dir/harness.c"
perl -e 'alarm 30; exec @ARGV' "$out/harness"
rm -rf "$out"
