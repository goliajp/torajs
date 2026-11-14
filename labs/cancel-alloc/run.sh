#!/usr/bin/env bash
# Allocations per cancelled timer and per aborted fetch, macOS only.
#
# usage: TR=<census tr> bash labs/cancel-alloc/run.sh [n] [port]
#   TR: a tr built with --cfg torajs_census (.dev/autorun/census_build.sh
#       prints its path); its products print `census alloc.count=` at exit
#   n:  operations per probe run (default 100; the fetch probes hold n
#       sockets at once, so keep 2n under `ulimit -n`)
#
# Every figure is a difference of two differences: a mode with the
# cancellations and one without, each at n and at 2n, so what a run
# does once (start-up, warm-up, exit) cancels out:
#   per op = ((with(2n) - without(2n)) - (with(n) - without(n))) / n
# alloc = the runtime allocator (census), libc = malloc/calloc/realloc
# through libSystem (mcount.dylib, a cross-check for code that bypasses
# the runtime allocator).
#
# exit: 0 measured · 2 a probe failed or the counter did not move
set -u
: "${TR:?TR must name a census tr}"
N="${1:-100}"
PORT="${2:-39517}"
HERE="$(cd "$(dirname "$0")" && pwd)"
W="${TMPDIR:-/tmp}/cancel-alloc-$$"
mkdir -p "$W"
cc -O2 -dynamiclib -o "$W/mcount.dylib" "$HERE/mcount.c" || exit 2
"$TR" build "$HERE/timer.ts" -o "$W/timer" || exit 2
"$TR" build "$HERE/fetch.ts" -o "$W/fetch" || exit 2

bun run "$HERE/hold.ts" "$PORT" > "$W/hold.log" 2>&1 &
HOLD=$!
trap 'kill $HOLD 2>/dev/null; rm -rf "$W"' EXIT
for _ in 1 2 3 4 5 6 7 8 9 10; do
  grep -q holding "$W/hold.log" && break
  sleep 0.5
done
grep -q holding "$W/hold.log" || { echo "hold server did not start" >&2; exit 2; }

# one run: prints "<census alloc.count> <libc count>"
count() {
  local out="$W/mc.$RANDOM"
  local a
  a=$(MCOUNT_OUT="$out" DYLD_INSERT_LIBRARIES="$W/mcount.dylib" \
    perl -e 'alarm 60; exec @ARGV' "$@" 2>&1 >/dev/null | awk -F= '/^census alloc.count=/{print $2}')
  [ -n "$a" ] || { echo "no census line from: $*" >&2; exit 2; }
  local l="n/a"
  [ -s "$out" ] && l=$(od -An -t u8 -N 8 "$out" | tr -d ' ')
  rm -f "$out"
  echo "$a $l"
}

# per op of `with` over `without`; args: label bin with without extra...
per_op() {
  local label=$1 bin=$2 with=$3 without=$4
  shift 4
  read -r w1a w1l <<< "$(count "$bin" "$with" "$N" "$@")"
  read -r o1a o1l <<< "$(count "$bin" "$without" "$N" "$@")"
  read -r w2a w2l <<< "$(count "$bin" "$with" $((2 * N)) "$@")"
  read -r o2a o2l <<< "$(count "$bin" "$without" $((2 * N)) "$@")"
  for v in "$w1a" "$o1a" "$w2a" "$o2a"; do [ -n "$v" ] || exit 2; done
  local alloc libc="n/a"
  alloc=$(echo "scale=3; (($w2a - $o2a) - ($w1a - $o1a)) / $N" | bc)
  if [ "$w1l" != n/a ] && [ "$o2l" != n/a ]; then
    libc=$(echo "scale=3; (($w2l - $o2l) - ($w1l - $o1l)) / $N" | bc)
  fi
  echo "$label alloc=$alloc libc=$libc (raw $with/$without n: $w1a/$o1a 2n: $w2a/$o2a)"
}

# per op of one mode alone, n against 2n
per_run() {
  local label=$1 bin=$2 mode=$3
  shift 3
  read -r a1 l1 <<< "$(count "$bin" "$mode" "$N" "$@")"
  read -r a2 l2 <<< "$(count "$bin" "$mode" $((2 * N)) "$@")"
  [ -n "$a1" ] && [ -n "$a2" ] || exit 2
  echo "$label alloc=$(echo "scale=3; ($a2 - $a1) / $N" | bc) (raw n: $a1 2n: $a2)"
}

# the counter must move: arming a timer allocates its cell
read -r s1 _ <<< "$(count "$W/timer" s "$N")"
read -r s2 _ <<< "$(count "$W/timer" s $((2 * N)))"
[ "$s2" -gt "$s1" ] || { echo "census alloc.count does not grow with armed timers ($s1, $s2): not a census tr?" >&2; exit 2; }
echo "check: arming a timer alloc=$(echo "scale=3; ($s2 - $s1) / $N" | bc)"

per_op "clearTimeout" "$W/timer" sc s
per_run "setTimeout+clearTimeout" "$W/timer" loop
per_op "abort in flight" "$W/fetch" a x "$PORT" /head
per_op "abort mid-body" "$W/fetch" a x "$PORT" /half
per_run "fetch+abort in flight" "$W/fetch" seq "$PORT" /head
