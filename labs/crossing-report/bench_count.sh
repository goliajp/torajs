#!/usr/bin/env bash
# usage: bench_count.sh <tr>
#
# Builds every bench/cases/*/main.ts with TORAJS_CROSSING_REPORT=1 and
# counts the sources whose check noted a crossing. The report is printed
# before linking, so a link failure does not change the count.
#
# exit 0: counted; 1: no source, or a source printed no report line;
# 2: the probe, which must note a crossing, noted none.
set -u

tr=${1:?usage: bench_count.sh <tr>}
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# the report lines of building $1 (stderr only; the build's exit code
# is not the measure)
report() {
  TORAJS_CROSSING_REPORT=1 perl -e 'alarm 300; exec @ARGV' \
    "$tr" build "$1" -o "$tmp/out.bin" 2>&1 >/dev/null | grep '^torajs-crossing'
}

probe=$(report "$here/probe.ts")
if ! grep -q '^torajs-crossing struct ' <<<"$probe"; then
  echo "crossing-bench probe noted nothing: report switch or report broken" >&2
  printf '%s\n' "$probe" >&2
  exit 2
fi

nonempty=0 sources=0 silent=0
for src in "$root"/bench/cases/*/main.ts; do
  [ -e "$src" ] || continue
  sources=$((sources + 1))
  name=$(basename "$(dirname "$src")")
  out=$(report "$src")
  summary=$(grep '^torajs-crossing-summary ' <<<"$out" | tail -n 1)
  if [ -z "$summary" ]; then
    silent=$((silent + 1))
    echo "crossing-bench silent $name" >&2
    continue
  fi
  case "$summary" in
    *" structs=0 classes=0") ;;
    *)
      nonempty=$((nonempty + 1))
      echo "crossing-bench nonempty $name: ${summary#torajs-crossing-summary }"
      grep -v '^torajs-crossing-summary ' <<<"$out" | sed "s/^/  /"
      ;;
  esac
done

echo "crossing-bench nonempty=$nonempty sources=$sources silent=$silent"
if [ "$sources" -eq 0 ] || [ "$silent" -gt 0 ]; then
  exit 1
fi
