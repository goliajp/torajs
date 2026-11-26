#!/usr/bin/env bash
# order-file.sh check|refresh|generate MAP ORDER
#
# ORDER is the ld -order_file crates/torajs-cli/build.rs passes for tr, MAP the link map the
# same build writes next to the binary (target/<triple>/release/tr.map). Rust v0 symbol
# names carry a per-crate disambiguator that cargo derives from the crate's metadata, so a
# toolchain or profile change renames every function while the code stays the same; the
# linker silently ignores entries it cannot match. An entry is a symbol name, or
# `<object>:<name>` for one of several copies of a name, the object as the leaf of its path
# in MAP's object list (an archive member's leaf names the member too, and the member's
# name changes whenever its crate's code does).
#
#   check    report the entries that name no __text symbol of MAP (an object entry: none of
#            that name in that object): a stale entry is a hot function the linker silently
#            places among the cold ones. One line and exit 0 by default (ld skips an entry it
#            cannot match, so the build is sound and only that function's placement is lost
#            until the order is regenerated); ORDER_STRICT=1 lists them and exits 1, for a
#            build that must link with every entry matched, such as the one after `generate`
#   refresh  rewrite ORDER in place, order kept: an entry MAP still has is kept as it is; a
#            renamed one gets the symbol of MAP with its demangled name (a bare entry: the
#            first by name when several copies share it; an object entry: the one copy in an
#            object of the same crate, dropped when there is none or several); the rest are
#            dropped, and an entry already written is not written again
#   generate rewrite ORDER from what the release tr executes. MAP is the map of a release build
#            (scripts/release-build.sh) and the tr next to it is the binary profiled: with
#            scripts/order-probe.c and scripts/fixed-entropy.c inserted it builds every
#            bench/cases/*/main.ts and runs an empty file and the startup source;
#            scripts/order-file-gen.py orders the functions each run executed
set -euo pipefail
# the map quotes literal strings, some of them not valid UTF-8
export LC_ALL=C

mode=${1:-}
map=${2:-}
order=${3:-}
[ -n "$mode" ] && [ -f "$map" ] && [ -f "$order" ] ||
    { echo "usage: order-file.sh check|refresh|generate MAP ORDER" >&2; exit 2; }

# the __text symbols of the map, one line for each form an entry can take: the mangled name
# (Mach-O leading underscore kept) and `<object leaf>:<name>`
text_symbols() {
    awk -F'\t' '
        function hex(s,    i, n) {
            n = 0
            for (i = 3; i <= length(s); i++) n = n * 16 + index("0123456789abcdef", substr(tolower(s), i, 1)) - 1
            return n
        }
        function index_of(s) { sub(/^\[ */, "", s); sub(/\].*/, "", s); return s + 0 }
        /^# Object files:/ { sec = 3; next }
        /^# Sections:/ { sec = 1; next }
        /^# Symbols:/ { sec = 2; next }
        /^#/ { next }
        sec == 3 && /^\[/ { leaf = $0; sub(/^\[ *[0-9]+\] /, "", leaf); sub(/.*\//, "", leaf); obj[index_of($0)] = leaf }
        sec == 1 && $4 == "__text" { lo = hex($1); hi = lo + hex($2) }
        sec == 2 && $1 ~ /^0x/ {
            a = hex($1)
            if (a >= lo && a < hi) {
                o = obj[index_of($3)]
                sub(/^\[ *[0-9]+\] /, "", $3)
                print $3
                print o ":" $3
            }
        }
    ' "$map"
}

case "$mode" in
check)
    missing=$(mktemp)
    trap 'rm -f "$missing"' EXIT
    read -r hit total < <(text_symbols | awk -v missing="$missing" '
        NR == FNR { if ($0 !~ /^(#|$)/) { want[$0] = 1; total++ }; next }
        ($0 in want) { hit++; delete want[$0] }
        END { for (w in want) print w > missing; print hit + 0, total + 0 }
    ' "$order" -)
    [ "$total" -gt 0 ] || { echo "order-file: $order is empty" >&2; exit 1; }
    echo "order-file: $hit of $total entries name a __text symbol of $map"
    [ "$hit" -eq "$total" ] || [ "${ORDER_STRICT:-0}" = 1 ] || {
        echo "order-file: $((total - hit)) stale entries (regenerate at the round close)"
        exit 0
    }
    [ "$hit" -eq "$total" ] || {
        {
            echo "order-file: $order is stale: $((total - hit)) entries name no function; the first 20:"
            grep -Fxf "$missing" "$order" | head -20 | sed 's/^.*://' | cut -c2- | c++filt | sed 's/^/    /'
            echo "order-file: scripts/order-file.sh refresh $map $order keeps every entry"
            echo "  the map still names and every entry whose demangled name is unchanged,"
            echo "  and drops the rest, among them a function"
            echo "  made generic, moved to another module or turned into an inherent method: add"
            echo "  those back by hand under their new names. This build was linked with the"
            echo "  stale order, so build again after the refresh."
        } >&2
        exit 1
    }
    ;;
refresh)
    python3 "$(dirname "$0")/order-file-gen.py" refresh "$map" "$order"
    ;;
generate)
    map="$(cd "$(dirname "$map")" && pwd)/$(basename "$map")"
    order="$(cd "$(dirname "$order")" && pwd)/$(basename "$order")"
    self="$(cd "$(dirname "$0")" && pwd)/$(basename "$0")"
    cd "$(dirname "$0")/.."
    tr="$(dirname "$map")/tr"
    # the probe is inserted at run time only; a tr that loads it on its own is not a release tr
    lc=$(otool -l "$tr")
    case "$lc" in *order-probe*) echo "order-file: $tr names order-probe in a load command" >&2; exit 1 ;; esac
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    mkdir -p "$work/probe"
    # which functions a run executes depends on std's random HashMap keys (a rehash runs or
    # not), so every profiled run has them fixed, or two generates differ
    cc -O2 -dynamiclib -o "$work/fixed-entropy.dylib" scripts/fixed-entropy.c
    cc -O2 -dynamiclib -o "$work/order-probe.dylib" scripts/order-probe.c
    probe() {
        ORDER_PROBE_OUT="$work/probe/$1.bin" ORDER_PROBE_TR="$tr" \
            DYLD_INSERT_LIBRARIES="$work/fixed-entropy.dylib:$work/order-probe.dylib" "$tr" "${@:2}"
    }
    inserted() {
        grep -q '^fixed-entropy active$' "$work/err" && grep -q '^order-probe active ' "$work/err" || {
            cat "$work/err" >&2
            echo "order-file: the libraries were not inserted into $tr ($1)" >&2
            exit 1
        }
    }
    n=0
    for dir in bench/cases/*/; do
        src=$(basename "$dir")
        "$tr" build "$dir/main.ts" -o "$work/plain" > /dev/null
        probe "build-$src" build "$dir/main.ts" -o "$work/probed" > /dev/null 2> "$work/err"
        inserted "build $src"
        cmp -s "$work/plain" "$work/probed" ||
            { echo "order-file: $tr builds $src differently under the probe" >&2; exit 1; }
        n=$((n + 1))
    done
    : > "$work/empty.ts"
    for run in empty="$work/empty.ts" startup=bench/cases/startup/main.ts; do
        rc=0
        "$tr" run "${run#*=}" > "$work/plain.out" 2> /dev/null || rc=$?
        prc=0
        probe "run-${run%%=*}" run "${run#*=}" > "$work/probed.out" 2> "$work/err" || prc=$?
        inserted "run ${run%%=*}"
        [ "$rc" = "$prc" ] && cmp -s "$work/plain.out" "$work/probed.out" || {
            echo "order-file: tr run ${run%%=*} exits $prc under the probe and $rc without, or prints otherwise" >&2
            exit 1
        }
    done
    {
        echo "# ld -order_file for tr: the functions of tr's __text the release tr executes, so the linker"
        echo "# packs them into the fewest pages. First the functions a minimal program's build runs (the"
        echo "# fixed cost every build pays), then the ones \`tr run\` of an empty file and of that program"
        echo "# adds, then, source by source over the bench suite from the one that needs the fewest further"
        echo "# functions up, the functions that source's build adds, the ones more sources share first: a"
        echo "# build touches the pages of the sources placed below it and few beyond them. An entry"
        echo "# \`<object>:<name>\` is the one copy of a name several objects define that the runs executed."
        echo "# Written by \`scripts/order-file.sh generate\`; when the check in scripts/release-build.sh"
        echo "# reports stale names, \`scripts/order-file.sh refresh\` rewrites them from the link map."
        python3 scripts/order-file-gen.py order "$map" "$work/probe"
    } > "$work/order"
    # an entry the linker cannot match would leave a function the runs executed among the cold ones
    ORDER_STRICT=1 bash "$self" check "$map" "$work/order" > /dev/null
    cp "$work/order" "$order"
    echo "order-file: $n sources profiled; build again to link tr with the new order"
    ;;
*)
    echo "order-file: unknown mode $mode" >&2
    exit 2
    ;;
esac
