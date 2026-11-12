#!/usr/bin/env bash
# order-file.sh check|refresh|generate MAP ORDER
#
# ORDER is the ld -order_file crates/torajs-cli/build.rs passes for tr, MAP the link map the
# same build writes next to the binary (target/<triple>/release/tr.map). Rust v0 symbol
# names carry a per-crate disambiguator that cargo derives from the crate's metadata, so a
# toolchain or profile change renames every function while the code stays the same; the
# linker silently ignores entries it cannot match.
#
#   check    report the entries that name no __text symbol of MAP: a stale entry is a
#            hot function the linker silently places among the cold ones. One line and
#            exit 0 by default (ld skips an entry it cannot match, so the build is sound
#            and only that function's placement is lost until the order is regenerated);
#            ORDER_STRICT=1 lists them and exits 1, as the round close does after
#            `generate`
#   refresh  rewrite ORDER in place, order kept: an entry MAP still has is kept as it is;
#            one whose demangled name a __text symbol of MAP carries gets that symbol's
#            current name (the first by name when several copies share it); the rest are
#            dropped, and a name already written is not written again
#   generate rewrite ORDER from what `tr build` executes. MAP is the map of a release build
#            (scripts/release-build.sh) of the same sources; a coverage-instrumented tr is
#            built from them in target/order-profile, embedding that build's runtime
#            archives so its artifacts are the release tr's, and builds every
#            bench/cases/*/main.ts; scripts/order-file-gen.py orders the functions each
#            build executed. Needs the toolchain's llvm-tools component.
set -euo pipefail
# the map quotes literal strings, some of them not valid UTF-8
export LC_ALL=C

mode=${1:-}
map=${2:-}
order=${3:-}
[ -n "$mode" ] && [ -f "$map" ] && [ -f "$order" ] ||
    { echo "usage: order-file.sh check|refresh|generate MAP ORDER" >&2; exit 2; }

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
    [ "$hit" -eq "$total" ] || [ "${ORDER_STRICT:-0}" = 1 ] || {
        echo "order-file: $((total - hit)) stale entries (regenerate at the round close)"
        exit 0
    }
    [ "$hit" -eq "$total" ] || {
        {
            echo "order-file: $order is stale: $((total - hit)) entries name no function; the first 20:"
            grep -Fxf "$missing" "$order" | head -20 | cut -c2- | c++filt | sed 's/^/    /'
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
    tmp=$(mktemp)
    trap 'rm -f "$tmp"' EXIT
    # demangled name -> current mangled name (c++filt demangles Rust v0; strip the Mach-O underscore)
    text_symbols | awk '{ print substr($0, 2) }' > "$tmp.cur"
    c++filt < "$tmp.cur" > "$tmp.cur.dm"
    grep -vE '^(#|$)' "$order" | awk '{ print substr($0, 2) }' > "$tmp.old"
    c++filt < "$tmp.old" > "$tmp.old.dm"
    grep -E '^(#|$)' "$order" > "$tmp"
    # an exact name keeps the copy generate chose among several of one generic; only a
    # renamed entry falls back to its demangled name
    paste -d'\t' "$tmp.old.dm" "$tmp.old" > "$tmp.olds"
    paste -d'\t' "$tmp.cur.dm" "$tmp.cur" | awk -F'\t' '
        NR == FNR {
            exact[$2] = 1
            if (!($1 in byname) || $2 < byname[$1]) byname[$1] = $2
            next
        }
        {
            name = ($2 in exact) ? $2 : (($1 in byname) ? byname[$1] : "")
            if (name == "") { dropped++; next }
            if (name in written) { merged++; next }
            written[name] = 1
            print "_" name
            kept++
        }
        END {
            printf "order-file: refreshed %d entries, dropped %d, merged %d\n", kept, dropped, merged + 0 > "/dev/stderr"
        }
    ' - "$tmp.olds" >> "$tmp"
    rm -f "$tmp.cur" "$tmp.cur.dm" "$tmp.old" "$tmp.old.dm" "$tmp.olds"
    cp "$tmp" "$order"
    ;;
generate)
    map="$(cd "$(dirname "$map")" && pwd)/$(basename "$map")"
    order="$(cd "$(dirname "$order")" && pwd)/$(basename "$order")"
    cd "$(dirname "$0")/.."
    host=$(rustc -vV | sed -n 's/^host: //p')
    tools="$(rustc --print sysroot)/lib/rustlib/$host/bin"
    [ -x "$tools/llvm-cov" ] && [ -x "$tools/llvm-profdata" ] ||
        { echo "order-file: no llvm-cov in $tools: rustup component add llvm-tools" >&2; exit 1; }
    rel=$(dirname "$map")
    target=$(basename "$(dirname "$rel")")
    prof=target/order-profile
    cov="$prof/$target/release"
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    mkdir -p "$cov" "$work/hot"
    # the instrumented tr must embed the release runtime archives, not instrumented ones:
    # they are put in place before the build and again after it, which relinks tr only if
    # the build replaced them
    for pass in 1 2; do
        cp -p "$rel"/libtorajs_*.a "$cov/"
        CARGO_TARGET_DIR=$prof \
            CARGO_UNSTABLE_BUILD_STD="core,alloc,std,panic_abort" \
            CARGO_UNSTABLE_UNSTABLE_OPTIONS=true \
            CARGO_UNSTABLE_BUILD_STD_FEATURES="panic-unwind,backtrace,profiler" \
            RUSTFLAGS="-Zunstable-options -A linker_messages --cfg=torajs_panic_runtime_active -C instrument-coverage" \
            cargo build --release --target "$target" -p torajs-cli
    done
    # which functions a build executes depends on std's random HashMap keys (a rehash runs or
    # not), so every instrumented build runs with them fixed or two generates differ
    cc -O2 -dynamiclib -o "$work/fixed-entropy.dylib" scripts/fixed-entropy.c
    n=0
    for dir in bench/cases/*/; do
        src=$(basename "$dir")
        "$rel/tr" build "$dir/main.ts" -o "$work/release" > /dev/null
        DYLD_INSERT_LIBRARIES="$work/fixed-entropy.dylib" LLVM_PROFILE_FILE="$work/p.profraw" \
            "$cov/tr" build "$dir/main.ts" -o "$work/cov" > /dev/null 2> "$work/cov.err"
        grep -q '^fixed-entropy active$' "$work/cov.err" ||
            { cat "$work/cov.err" >&2; echo "order-file: fixed-entropy.dylib was not inserted into $cov/tr" >&2; exit 1; }
        cmp -s "$work/release" "$work/cov" ||
            { echo "order-file: the instrumented tr builds $src differently from $rel/tr" >&2; exit 1; }
        "$tools/llvm-profdata" merge -sparse -o "$work/p.profdata" "$work/p.profraw"
        # llvm-cov warns that 3 functions have mismatched data on every source but startup
        # (i128::ilog2, u128's bitor and shr): the profile counts them, the binary's coverage
        # map holds only their unused-function record (hash 0), and neither tr has a symbol
        # for them, so the order cannot place them either way
        "$tools/llvm-cov" export "$cov/tr" -instr-profile="$work/p.profdata" -format=text \
            -skip-expansions > "$work/p.json"
        python3 scripts/order-file-gen.py executed "$work/p.json" > "$work/hot/$src.txt"
        rm "$work/p.profraw"
        n=$((n + 1))
    done
    [ -s "$work/hot/startup.txt" ] || { echo "order-file: no startup source in bench/cases" >&2; exit 1; }
    {
        echo "# ld -order_file for tr: the __text symbols \`tr build\` executes, so the linker packs them"
        echo "# into the fewest pages. First the functions a minimal program's build needs (the fixed cost"
        echo "# every build pays), then, source by source over the bench suite from the one that needs the"
        echo "# fewest further functions up, the functions that source adds, the ones more sources share"
        echo "# first: a build touches the pages of the sources placed below it and few beyond them."
        echo "# Written by \`scripts/order-file.sh generate\`; when the check in scripts/release-build.sh"
        echo "# reports stale names, \`scripts/order-file.sh refresh\` rewrites them from the link map."
        python3 scripts/order-file-gen.py order "$map" "$work/hot"
    } > "$work/order"
    cp "$work/order" "$order"
    echo "order-file: $n sources profiled; build again to link tr with the new order"
    ;;
*)
    echo "order-file: unknown mode $mode" >&2
    exit 2
    ;;
esac
