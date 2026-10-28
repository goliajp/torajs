#!/usr/bin/env bash
# order-file.sh check|refresh MAP ORDER
#
# ORDER is the ld -order_file crates/torajs-cli/build.rs passes for tr, MAP the link map the
# same build writes next to the binary (target/<triple>/release/tr.map). Rust v0 symbol
# names carry a per-crate disambiguator that cargo derives from the crate's metadata, so a
# toolchain or profile change renames every function while the code stays the same; the
# linker silently ignores entries it cannot match.
#
#   check    exit 1 when any entry names no __text symbol of MAP: a stale entry is a
#            hot function the linker silently places among the cold ones
#   refresh  rewrite ORDER in place: every entry whose demangled name a __text symbol of
#            MAP carries gets that symbol's current name, order kept; the rest are dropped
set -euo pipefail
# the map quotes literal strings, some of them not valid UTF-8
export LC_ALL=C

mode=${1:-}
map=${2:-}
order=${3:-}
[ -n "$mode" ] && [ -f "$map" ] && [ -f "$order" ] ||
    { echo "usage: order-file.sh check|refresh MAP ORDER" >&2; exit 2; }

# the __text symbols of the map, one mangled name per line (Mach-O leading underscore kept)
text_symbols() {
    awk -F'\t' '
        function hex(s,    i, n) {
            n = 0
            for (i = 3; i <= length(s); i++) n = n * 16 + index("0123456789abcdef", substr(tolower(s), i, 1)) - 1
            return n
        }
        /^# Sections:/ { sec = 1; next }
        /^# Symbols:/ { sec = 2; next }
        /^#/ { next }
        sec == 1 && $4 == "__text" { lo = hex($1); hi = lo + hex($2) }
        sec == 2 && $1 ~ /^0x/ { a = hex($1); if (a >= lo && a < hi) { sub(/^\[ *[0-9]+\] /, "", $3); print $3 } }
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
    [ "$hit" -eq "$total" ] || {
        {
            echo "order-file: $order is stale: $((total - hit)) entries name no function; the first 20:"
            grep -Fxf "$missing" "$order" | head -20 | cut -c2- | c++filt | sed 's/^/    /'
            echo "order-file: scripts/order-file.sh refresh $map $order keeps every entry"
            echo "  whose demangled name is unchanged and drops the rest, among them a function"
            echo "  made generic, moved to another module or turned into an inherent method: add"
            echo "  those back by hand under their new names. This build was linked with the"
            echo "  stale order, so build again after the refresh."
        } >&2
        exit 1
    }
    ;;
refresh)
    tmp=$(mktemp)
    trap 'rm -f "$tmp"' EXIT
    # demangled name -> current mangled name (c++filt demangles Rust v0; strip the Mach-O underscore)
    text_symbols | awk '{ print substr($0, 2) }' > "$tmp.cur"
    c++filt < "$tmp.cur" > "$tmp.cur.dm"
    grep -vE '^(#|$)' "$order" | awk '{ print substr($0, 2) }' > "$tmp.old"
    c++filt < "$tmp.old" > "$tmp.old.dm"
    grep -E '^(#|$)' "$order" > "$tmp"
    paste -d'\t' "$tmp.cur.dm" "$tmp.cur" | awk -F'\t' '
        NR == FNR { if (!($1 in cur)) cur[$1] = $2; next }
        { if ($0 in cur) { print "_" cur[$0]; kept++ } else dropped++ }
        END { printf "order-file: refreshed %d entries, dropped %d\n", kept, dropped > "/dev/stderr" }
    ' - "$tmp.old.dm" >> "$tmp"
    rm -f "$tmp.cur" "$tmp.cur.dm" "$tmp.old" "$tmp.old.dm"
    cp "$tmp" "$order"
    ;;
*)
    echo "order-file: unknown mode $mode" >&2
    exit 2
    ;;
esac
