#!/usr/bin/env python3
"""Helpers of scripts/order-file.sh.

  order MAP PROBEDIR   print the -order_file entries for the __text symbols of MAP (an ld
                       -map file) that the records in PROBEDIR (scripts/order-probe.c) saw run
  refresh MAP ORDER    rewrite ORDER for MAP in place (see order-file.sh)

PROBEDIR holds build-<source>.bin, one per bench source, and run-empty.bin and
run-startup.bin. `order` lays out three groups:
  1. the functions the build of the startup source runs, the cost every build pays
  2. the ones `tr run` of an empty file and of the startup source add
  3. source by source, from the one that needs the fewest functions beyond group 1 up,
     the functions that source's build adds, those more sources run first
Within groups 1 and 2, and on equal counts in 3, entries go by demangled name, then
mangled name, then object file, never by MAP's addresses: MAP comes from a tr linked
with the previous order, so an address tie-break would carry that order into the next.

A record names a function by its address, so it tells apart the copies of one name
(a derived impl has one in every crate that uses it). A name MAP gives one __text
symbol is written bare; a name several carry is written `<object>:<name>`, the object
as MAP's object list spells its leaf (`libfoo-<hash>.rlib(<member>.o)` for an archive
member), which ld places alone. A bare name would place every copy.
"""
import array
import collections
import glob
import os
import re
import struct
import subprocess
import sys

MAGIC = 0x31626F7270726F


def demangle(names):
    out = subprocess.run(
        ["c++filt"], input="\n".join(names) + "\n", capture_output=True, text=True, check=True
    ).stdout.split("\n")
    return dict(zip(names, out))


class Map:
    """the __text symbols of an ld -map file: address, size, name (Mach-O underscore
    stripped) and the leaf of the object file that defined it"""

    def __init__(self, path):
        objects = {}
        self.syms = []
        text = None
        sec = None
        for line in open(path, errors="replace"):
            if line.startswith("# Object files:"):
                sec = "objects"
            elif line.startswith("# Sections:"):
                sec = "sections"
            elif line.startswith("# Symbols:"):
                sec = "symbols"
            elif line.startswith("#"):
                continue
            elif sec == "objects" and line.startswith("["):
                idx, path_ = line.rstrip("\n").split("] ", 1)
                objects[int(idx[1:])] = path_.rsplit("/", 1)[-1]
            elif sec == "sections":
                f = line.split("\t")
                if len(f) >= 4 and f[3].strip() == "__text":
                    text = (int(f[0], 16), int(f[0], 16) + int(f[1], 16))
            elif sec == "symbols" and line.startswith("0x"):
                f = line.rstrip("\n").split("\t")
                a = int(f[0], 16)
                if text and text[0] <= a < text[1]:
                    idx, name = f[2].split("] ", 1)
                    self.syms.append((a, int(f[1], 16), name[1:], objects[int(idx[1:])]))
        self.copies = collections.Counter(s[2] for s in self.syms)
        # a zero-size symbol is an alias at the address of the function behind it
        self.at = {s[0]: s for s in self.syms if s[1] > 0}

    def entry(self, sym):
        _, _, name, obj = sym
        return "_" + name if self.copies[name] == 1 else f"{obj}:_{name}"


def load(path):
    data = open(path, "rb").read()
    magic, _, _, _, nfn, _, _, foreign, threads = struct.unpack_from("<9Q", data, 0)
    if magic != MAGIC:
        sys.exit(f"order-file: {path} is not an order-probe record")
    cap = (len(data) - 4096) // 16
    addr = array.array("Q")
    addr.frombytes(data[4096 : 4096 + nfn * 8])
    seq = array.array("I")
    seq.frombytes(data[4096 + cap * 12 : 4096 + cap * 12 + nfn * 4])
    return list(addr), {addr[i] for i in range(nfn) if seq[i]}, foreign, threads


def order(mapf, probedir):
    m = Map(mapf)
    starts = set(m.at)
    runs = {}
    threads = 0
    for pf in sorted(glob.glob(os.path.join(probedir, "*.bin"))):
        name = os.path.basename(pf)[:-4]
        addrs, ran, foreign, n = load(pf)
        # a probe that missed functions, or a map of another binary, leaves code unordered
        if set(addrs) != starts:
            sys.exit(f"order-file: {name}: {len(addrs)} function starts, the map has {len(starts)} functions")
        if not ran or foreign:
            sys.exit(f"order-file: {name}: {len(ran)} functions ran, {foreign} foreign traps")
        runs[name] = ran
        threads = max(threads, n)
    if "build-startup" not in runs or "run-empty" not in runs or "run-startup" not in runs:
        sys.exit(f"order-file: {probedir} lacks build-startup, run-empty or run-startup")
    dm = demangle(sorted({m.at[a][2] for r in runs.values() for a in r}))
    key = {a: (dm[m.at[a][2]], m.at[a][2], m.at[a][3]) for r in runs.values() for a in r}
    startup = runs.pop("build-startup")
    empty = runs.pop("run-empty")
    run = (empty | runs.pop("run-startup")) - startup
    builds = {name[6:]: r for name, r in runs.items() if name.startswith("build-")}
    count = collections.Counter(a for r in builds.values() for a in r)
    seq = sorted(startup, key=key.get) + sorted(run, key=key.get)
    placed = set(seq)
    for src in sorted(builds, key=lambda s: (len(builds[s] - startup), s)):
        need = sorted(builds[src] - placed, key=lambda a: (-count[a], key[a]))
        seq += need
        placed.update(need)
    if empty - placed:
        sys.exit(f"order-file: {len(empty - placed)} functions an empty program runs are not placed")
    entries = [m.entry(m.at[a]) for a in seq]
    glue = sum(1 for a in seq if "drop_glue" in key[a][0] or "drop_in_place" in key[a][0])
    if not glue:
        sys.exit("order-file: no drop glue among the entries: the records are not of the release tr")
    for e in entries:
        print(e)
    print(
        f"order-file: {len(seq)} of {len(starts)} functions, {sum(m.at[a][1] for a in seq)} bytes; "
        f"{len(startup)} from startup, {len(run)} from tr run, {len(seq) - len(startup) - len(run)} from "
        f"{len(builds)} further sources; {sum(':' in e for e in entries)} entries name their object; "
        f"{glue} drop glue; at most {threads} threads trapped",
        file=sys.stderr,
    )


CRATE = re.compile(r"^(?:lib)?([A-Za-z0-9_]+)-[0-9a-f]{16}[.(]")


def refresh(mapf, orderf):
    """keep an entry MAP still has; give a renamed one the symbol with its demangled name
    (a bare entry: the first by name of the copies; an object entry: the one copy in an
    object of the same crate, dropped when there is none or several); write a name once"""
    m = Map(mapf)
    lines = open(orderf).read().splitlines()
    head = [l for l in lines if not l or l.startswith("#")]
    old = [l for l in lines if l and not l.startswith("#")]
    cur = {"_" + s[2] for s in m.syms} | {f"{s[3]}:_{s[2]}" for s in m.syms}
    oldnames = [e.rsplit(":", 1)[-1][1:] for e in old]
    dm = demangle(sorted({s[2] for s in m.syms} | set(oldnames)))
    bare = {}
    bycrate = collections.defaultdict(list)
    for s in m.syms:
        d = dm[s[2]]
        if d not in bare or s[2] < bare[d]:
            bare[d] = s[2]
        c = CRATE.match(s[3])
        bycrate[(c.group(1) if c else s[3], d)].append(s)
    out, kept, dropped, merged = [], 0, 0, 0
    written = set()
    for e, n in zip(old, oldnames):
        if e in cur:
            new = e
        elif ":" in e:
            c = CRATE.match(e)
            hits = bycrate.get((c.group(1), dm[n]), []) if c else []
            new = f"{hits[0][3]}:_{hits[0][2]}" if len(hits) == 1 else None
        else:
            new = "_" + bare[dm[n]] if dm[n] in bare else None
        if new is None:
            dropped += 1
        elif new in written:
            merged += 1
        else:
            written.add(new)
            out.append(new)
            kept += 1
    open(orderf, "w").write("\n".join(head + out) + "\n")
    print(f"order-file: refreshed {kept} entries, dropped {dropped}, merged {merged}", file=sys.stderr)


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "order":
        order(sys.argv[2], sys.argv[3])
    elif len(sys.argv) == 4 and sys.argv[1] == "refresh":
        refresh(sys.argv[2], sys.argv[3])
    else:
        sys.exit("usage: order-file-gen.py order MAP PROBEDIR | refresh MAP ORDER")
