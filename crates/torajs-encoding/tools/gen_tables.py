#!/usr/bin/env python3
"""Generate torajs-encoding's encoding.rs and index.rs from the WHATWG
Encoding Standard data files (encodings.json, index-<name>.txt).

usage: gen_tables.py <data dir> <crate src dir>
then: rustfmt --edition 2024 <crate src dir>/index.rs

The data dir holds the standard's encodings.json and the
index-<name>.txt of every single-byte encoding. Nothing in the build
runs this script.
"""
import json
import re
import sys

data, out = sys.argv[1], sys.argv[2]
groups = json.load(open(f"{data}/encodings.json"))
encs = [e for g in groups for e in g["encodings"]]
single = [e["name"] for e in groups[1]["encodings"]]


def variant(name):
    parts = re.split(r"[-_]", name)
    s = ""
    for p in parts:
        if s and s[-1].isdigit() and p[0].isdigit():
            s += "_"
        s += p[0].upper() + p[1:].lower()
    return s


def table_of(name):
    # ISO-8859-8-I decodes with ISO-8859-8's index
    n = name.lower()
    return "iso-8859-8" if n == "iso-8859-8-i" else n


def static_of(table):
    return table.upper().replace("-", "_")


HEAD = """// CODEGEN: tools/gen_tables.py over the WHATWG Encoding Standard's data
// files https://encoding.spec.whatwg.org/encodings.json and
// https://encoding.spec.whatwg.org/index-<name>.txt, then rustfmt; do not
// edit by hand.
"""

# encoding.rs
lines = [HEAD, "//! The encodings of the Encoding Standard (§4) and their labels.\n"]
lines.append("/// An encoding of the Encoding Standard, in the order of its table (§4.2).")
lines.append("#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]")
lines.append("#[repr(u8)]")
lines.append("pub enum Encoding {")
for e in encs:
    lines.append(f"    /// `{e['name']}`")
    lines.append(f"    {variant(e['name'])},")
lines.append("}\n")
lines.append("impl Encoding {")
lines.append("    /// Every encoding, in discriminant order.")
lines.append(f"    pub const ALL: [Encoding; {len(encs)}] = [")
for e in encs:
    lines.append(f"        Encoding::{variant(e['name'])},")
lines.append("    ];\n")
lines.append("    /// The encoding's name, as the standard spells it.")
lines.append("    pub const fn name(self) -> &'static str {")
lines.append("        match self {")
for e in encs:
    lines.append(f"            Encoding::{variant(e['name'])} => \"{e['name']}\",")
lines.append("        }")
lines.append("    }\n")
lines.append("    /// The index a legacy single-byte encoding decodes with.")
lines.append("    pub fn single_byte_index(self) -> Option<&'static crate::single_byte::Index> {")
lines.append("        use crate::index::*;")
lines.append("        Some(match self {")
for n in single:
    lines.append(f"            Encoding::{variant(n)} => &{static_of(table_of(n))},")
lines.append("            _ => return None,")
lines.append("        })")
lines.append("    }")
lines.append("}\n")
labels = sorted((l, e["name"]) for e in encs for l in e["labels"])
assert all(l == l.lower() and l.isascii() and " " not in l for l, _ in labels)
lines.append("/// Every label, sorted, separated by single spaces.")
lines.append("pub(crate) const LABELS: &str = \"\\")
row = ""
for l, _ in labels:
    if len(row) + len(l) + 1 > 90:
        lines.append(row + "\\")
        row = ""
    row += l + " "
lines.append(row.rstrip() + "\";\n")
lines.append("/// The encoding of each label of [`LABELS`], in the same order.")
lines.append(f"pub(crate) const LABEL_ENCODINGS: [Encoding; {len(labels)}] = [")
for _, n in labels:
    lines.append(f"    Encoding::{variant(n)},")
lines.append("];")
open(f"{out}/encoding.rs", "w").write("\n".join(lines) + "\n")

# index.rs
lines = [HEAD, "//! The legacy single-byte indexes (§9): entry `p` is the code point of",
         "//! byte `0x80 + p`, 0 where the index has no entry.\n",
         "use crate::single_byte::Index;\n"]
seen = []
for n in single:
    t = table_of(n)
    if t in seen:
        continue
    seen.append(t)
    vals = [0] * 128
    for ln in open(f"{data}/index-{t}.txt", encoding="utf-8"):
        if ln.startswith("#") or not ln.strip():
            continue
        p, cp = ln.split("\t")[:2]
        cp = int(cp, 16)
        assert 0 < cp <= 0xFFFF
        vals[int(p)] = cp
    lines.append(f"/// index-{t}.txt")
    lines.append(f"pub static {static_of(t)}: Index = Index([")
    for i in range(0, 128, 8):
        lines.append("    " + " ".join(f"0x{v:04X}," for v in vals[i:i + 8]))
    lines.append("]);\n")
open(f"{out}/index.rs", "w").write("\n".join(lines))
print(len(encs), "encodings", len(labels), "labels", len(seen), "indexes")
