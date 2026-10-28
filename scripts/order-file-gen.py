#!/usr/bin/env python3
"""Helpers of scripts/order-file.sh generate.

  executed EXPORT.json   print the functions an `llvm-cov export` JSON counts as
                         executed (count > 0), one v0 mangled name per line
  order MAP HOTDIR       print the -order_file entries for the __text symbols of
                         MAP (an ld -map file) that HOTDIR/<source>.txt lists name

`order` lays out first the functions the build of HOTDIR/startup.txt executes,
the cost every build pays; then, source by source from the one that needs the
fewest functions beyond them up, the functions that source adds, those more
sources execute first, address order last. A build then touches the pages of
the sources placed ahead of it and few beyond them. Names are matched
demangled: the instrumented tr's crate disambiguators differ from MAP's.
"""
import glob
import json
import os
import subprocess
import sys


def demangle(names):
    out = subprocess.run(
        ["c++filt"], input="\n".join(names) + "\n", capture_output=True, text=True, check=True
    ).stdout.split("\n")
    return dict(zip(names, out))


def text_symbols(path):
    """(address, size, mangled name without the Mach-O underscore) of every __text symbol"""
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
                    syms.append((a, int(f[1], 16), f[2].split("] ", 1)[1][1:]))
    syms.sort()
    return syms


def executed(path):
    fns = json.load(open(path))["data"][0]["functions"]
    for name in sorted({f["name"] for f in fns if f["count"] > 0}):
        print(name)


def order(mapf, hotdir):
    syms = text_symbols(mapf)
    rank = {n: i for i, (_, _, n) in enumerate(syms)}
    dm = demangle([n for _, _, n in syms])
    byname = {}
    for _, _, n in syms:
        byname.setdefault(dm[n], n)
    hot = {}
    for hf in sorted(glob.glob(os.path.join(hotdir, "*.txt"))):
        names = sorted(l.strip() for l in open(hf) if l.strip())
        d = demangle(names)
        hot[os.path.basename(hf)[:-4]] = {byname[d[x]] for x in names if d[x] in byname}
    startup = hot.pop("startup")
    count = {}
    for fns in hot.values():
        for n in fns:
            count[n] = count.get(n, 0) + 1
    seq = sorted(startup, key=rank.get)
    placed = set(startup)
    for src in sorted(hot, key=lambda s: len(hot[s] - startup)):
        need = sorted(hot[src] - placed, key=lambda n: (-count[n], rank[n]))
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
