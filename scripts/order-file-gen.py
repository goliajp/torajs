#!/usr/bin/env python3
"""Helpers of scripts/order-file.sh generate.

  executed EXPORT.json   print the functions an `llvm-cov export` JSON counts as
                         executed (count > 0), one v0 mangled name per line
  order MAP HOTDIR       print the -order_file entries for the __text symbols of
                         MAP (an ld -map file) that HOTDIR/<source>.txt lists name

`order` lays out first the functions the build of HOTDIR/startup.txt executes,
the cost every build pays; then, source by source from the one that needs the
fewest functions beyond them up, the functions that source adds, those more
sources execute first. Ties go by demangled name, then mangled name, never by
MAP's addresses: MAP comes from a tr linked with the previous order, so an
address tie-break would carry that order into the next one.

Names are matched mangled, so a generic instantiated in several crates is
placed only in the copies the build ran. The instrumented build resolves some
crates with other features than the release build (cargo selects other
packages), which gives them another disambiguator and every name that mentions
them another spelling: v0_respell.py rewrites those crate roots, and the
backrefs behind them, to MAP's spelling.
"""
import glob
import json
import os
import subprocess
import sys

from v0_respell import V0, rename_map, respell


def demangle(names):
    out = subprocess.run(
        ["c++filt"], input="\n".join(names) + "\n", capture_output=True, text=True, check=True
    ).stdout.split("\n")
    return dict(zip(names, out))


def text_symbols(path):
    """mangled name without the Mach-O underscore of every __text symbol, in address order"""
    syms = []
    text = None
    sec = None
    for line in open(path, errors="replace"):
        if line.startswith("# Sections:"):
            sec = "sections"
        elif line.startswith("# Symbols:"):
            sec = "symbols"
        elif not line.startswith("#"):
            f = line.rstrip("\n").split("\t")
            if sec == "sections" and len(f) >= 4 and f[3] == "__text":
                text = (int(f[0], 16), int(f[0], 16) + int(f[1], 16))
            elif sec == "symbols" and len(f) >= 3 and f[0].startswith("0x"):
                a = int(f[0], 16)
                if text and text[0] <= a < text[1]:
                    syms.append((a, f[2].split("] ", 1)[1][1:]))
    syms.sort()
    return [n for _, n in syms]


def executed(path):
    fns = json.load(open(path))["data"][0]["functions"]
    for name in sorted({f["name"] for f in fns if f["count"] > 0}):
        print(name)


def order(mapf, hotdir):
    syms = text_symbols(mapf)
    present = set(syms)
    lists = {}
    for hf in sorted(glob.glob(os.path.join(hotdir, "*.txt"))):
        lists[os.path.basename(hf)[:-4]] = sorted({l.strip() for l in open(hf) if l.strip()})
    inst = sorted(set().union(*lists.values()))
    spelled = respell(V0(rename_map(inst, syms), set()), inst)
    hot = {src: {spelled[n] for n in names} & present for src, names in lists.items()}
    dm = demangle(syms)
    key = {n: (dm[n], n) for n in syms}
    startup = hot.pop("startup")
    count = {}
    for fns in hot.values():
        for n in fns:
            count[n] = count.get(n, 0) + 1
    seq = sorted(startup, key=key.get)
    placed = set(startup)
    for src in sorted(hot, key=lambda s: (len(hot[s] - startup), s)):
        need = sorted(hot[src] - placed, key=lambda n: (-count[n], key[n]))
        seq += need
        placed.update(need)
    for n in seq:
        print("_" + n)
    print(
        f"order-file: {len(seq)} of {len(syms)} __text symbols, {len(startup)} from startup, "
        f"{len(hot)} further sources",
        file=sys.stderr,
    )


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "executed":
        executed(sys.argv[2])
    elif len(sys.argv) == 4 and sys.argv[1] == "order":
        order(sys.argv[2], sys.argv[3])
    else:
        sys.exit("usage: order-file-gen.py executed EXPORT.json | order MAP HOTDIR")
