"""Re-spelling of Rust v0 symbol names (RFC 2603) across two builds.

Two builds of the same sources can give a crate another disambiguator (cargo
resolves it with other features), and with it every name that mentions the
crate another spelling. V0 rewrites the crate roots of a name to the other
build's disambiguators and moves every backref behind them, so the result is
the name the other build gives the same function. Used by order-file-gen.py.
"""
import sys

B62 = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
BASIC = set("abcdefhijlmnopstuvxyz")


def b62(n):
    if n == 0:
        return "_"
    n -= 1
    s = ""
    while True:
        s = B62[n % 62] + s
        n //= 62
        if n == 0:
            return s + "_"


class V0:
    """Re-spells a v0 symbol (RFC 2603) with crate root disambiguators replaced
    by roots[(crate, disambiguator)], keeping every backref on its production;
    records each crate root it reads in self.seen. Raises ValueError on input
    it does not parse."""

    def __init__(self, roots, seen):
        self.roots, self.seen = roots, seen

    def run(self, s):
        if not s.startswith("_R"):
            return s
        self.s, self.i, self.out, self.pos = s, 2, ["_R"], {}
        self.olen = 2
        while self.peek().isdigit():
            self.emit(self.take())
        self.path()
        if self.i < len(s) and s[self.i].isupper():
            self.path()
        if self.i < len(s) and s[self.i] != ".":
            raise ValueError(s)
        return "".join(self.out) + s[self.i :]

    def peek(self):
        return self.s[self.i] if self.i < len(self.s) else ""

    def take(self):
        c = self.peek()
        if not c:
            raise ValueError(self.s)
        self.i += 1
        return c

    def emit(self, t):
        self.out.append(t)
        self.olen += len(t)

    def num62(self):
        start = self.i
        while self.peek() != "_":
            self.take()
        digits = self.s[start : self.i]
        self.take()
        if not digits:
            return 0
        n = 0
        for c in digits:
            n = n * 62 + B62.index(c)
        return n + 1

    def copy62(self, tag):
        self.emit(tag + b62(self.num62()))

    def ident(self, crate=False):
        dis = None
        if self.peek() == "s":
            self.take()
            start = self.i
            self.num62()
            dis = self.s[start : self.i]
        u = self.take() if self.peek() == "u" else ""
        start = self.i
        # a decimal number has no leading zero: "0" ends it
        if self.take() != "0":
            while self.peek().isdigit():
                self.take()
        if not self.s[start].isdigit():
            raise ValueError(self.s)
        n = int(self.s[start : self.i])
        sep = self.take() if self.peek() == "_" else ""
        name = self.s[self.i : self.i + n]
        if len(name) != n:
            raise ValueError(self.s)
        self.i += n
        if crate:
            self.seen.add((u + name, dis))
            dis = self.roots.get((u + name, dis), dis)
        self.emit(("s" + dis if dis is not None else "") + u + str(n) + sep + name)

    def mark(self):
        self.pos[self.i - 2] = self.olen - 2

    def backref(self):
        # a backref may itself be the target of a later one
        self.mark()
        self.take()
        t = self.num62()
        if t not in self.pos:
            raise ValueError(self.s)
        self.emit("B" + b62(self.pos[t]))

    def path(self):
        if self.peek() == "B":
            return self.backref()
        self.mark()
        c = self.take()
        self.emit(c)
        if c == "C":
            self.ident(crate=True)
        elif c == "M":
            self.impl_path()
            self.type()
        elif c == "X":
            self.impl_path()
            self.type()
            self.path()
        elif c == "Y":
            self.type()
            self.path()
        elif c == "N":
            self.emit(self.take())
            self.path()
            self.ident()
        elif c == "I":
            self.path()
            while self.peek() != "E":
                self.generic_arg()
            self.emit(self.take())
        else:
            raise ValueError(self.s)

    def impl_path(self):
        if self.peek() == "s":
            self.take()
            self.copy62("s")
        self.path()

    def generic_arg(self):
        if self.peek() == "L":
            self.take()
            self.copy62("L")
        elif self.peek() == "K":
            self.emit(self.take())
            self.const()
        else:
            self.type()

    def lifetime_opt(self):
        if self.peek() == "L":
            self.take()
            self.copy62("L")

    def binder_opt(self):
        if self.peek() == "G":
            self.take()
            self.copy62("G")

    def type(self):
        c = self.peek()
        if c in "CMXYNIB":
            return self.path()
        self.mark()
        self.emit(self.take())
        if c not in BASIC:
            if c == "A":
                self.type()
                self.const()
            elif c in "SPO":
                self.type()
            elif c in "RQ":
                self.lifetime_opt()
                self.type()
            elif c == "T":
                while self.peek() != "E":
                    self.type()
                self.emit(self.take())
            elif c == "F":
                self.binder_opt()
                if self.peek() == "U":
                    self.emit(self.take())
                if self.peek() == "K":
                    self.emit(self.take())
                    if self.peek() == "C":
                        self.emit(self.take())
                    else:
                        self.ident()
                while self.peek() != "E":
                    self.type()
                self.emit(self.take())
                self.type()
            elif c == "D":
                self.binder_opt()
                while self.peek() != "E":
                    self.path()
                    while self.peek() == "p":
                        self.emit(self.take())
                        self.ident()
                        self.type()
                self.emit(self.take())
                self.lifetime_opt()
            else:
                raise ValueError(self.s)

    def const(self):
        c = self.peek()
        if c == "B":
            return self.backref()
        self.mark()
        if c == "p":
            self.emit(self.take())
            return
        if c not in BASIC:
            raise ValueError(self.s)
        self.emit(self.take())
        start = self.i
        if self.peek() == "n":
            self.take()
        while self.peek() != "_":
            if self.take() not in "0123456789abcdef":
                raise ValueError(self.s)
        self.take()
        self.emit(self.s[start : self.i])


def respell(v, names):
    """{name: v's spelling of it}; a v0 name v cannot parse ends the run: kept as it was, it
    would match nothing and its function would drop out of the order unseen"""
    out = {}
    bad = []
    for n in names:
        try:
            out[n] = v.run(n)
        except ValueError:
            bad.append(n)
    if bad:
        sys.exit(f"v0_respell: {len(bad)} v0 names this parser cannot read, the first: {bad[0]}")
    return out


def crate_roots(names):
    """{crate name: set of disambiguators} over the crate roots of names"""
    seen = set()
    respell(V0({}, seen), names)
    out = {}
    for crate, dis in seen:
        out.setdefault(crate, set()).add(dis)
    return out


def rename_map(src, dst):
    """the V0 roots that re-spell names of the build src comes from as the build of dst
    names them: every crate with one disambiguator on each side, not the same one"""
    ri, rm = crate_roots(src), crate_roots(dst)
    roots = {}
    for crate, dis in sorted(ri.items()):
        if crate not in rm or dis <= rm[crate]:
            continue
        if len(dis) == 1 and len(rm[crate]) == 1:
            roots[(crate, next(iter(dis)))] = next(iter(rm[crate]))
        else:
            sys.exit(
                f"v0_respell: crate {crate} has disambiguators {sorted(map(str, dis))} on one "
                f"side, {sorted(map(str, rm[crate]))} on the other: no one spelling to give "
                "the names through it"
            )
    return roots
