// Map.forEach callbacks of every call shape that return a heap value on
// the first visit and throw on the second: the walk stops at the throw, and
// the catch block's fresh objects read back intact
class P {
  a: number;
  b: string;
  constructor(a: number, b: string) {
    this.a = a;
    this.b = b;
  }
}

const c = new Map<string, number>([["x", 1], ["y", 2], ["z", 3]]);
const fc = new Map<string, () => number>([["x", () => 1], ["y", () => 2], ["z", () => 3]]);
const ctx = { tag: "ctx" };
let n = 0;

function after(label: string, e: unknown): void {
  const p = new P(10, "p");
  const q = new P(20, "q");
  console.log(label, (e as Error).message, p.a + q.a, p.b + q.b, n);
}

function mk(): (v: number, k: string) => P {
  return (v, k) => {
    if (++n == 2) throw new Error("unknown " + v);
    return new P(v, "u" + k);
  };
}
const unknown = mk();

// direct call of a literal arrow
n = 0;
try {
  c.forEach((v, k) => {
    if (++n == 2) throw new Error("arrow " + v);
    return new P(v, "a" + k);
  });
} catch (e) {
  after("arrow", e);
}
n = 0;
try {
  c.forEach(function (this: { tag: string }, v: number) {
    if (++n == 2) throw new Error("arrow-this " + this.tag + v);
    return { p: v, t: this.tag };
  }, ctx);
} catch (e) {
  after("arrow-this", e);
}

// a closure the call site cannot see into
n = 0;
try {
  c.forEach(unknown);
} catch (e) {
  after("unknown", e);
}
n = 0;
try {
  c.forEach(unknown, ctx);
} catch (e) {
  after("unknown-this", e);
}

// a callback that reads its arguments object
n = 0;
try {
  c.forEach(function () {
    if (++n == 2) throw new Error("argv " + arguments[0]);
    return "s" + arguments[0] + arguments[1];
  });
} catch (e) {
  after("argv", e);
}
n = 0;
try {
  c.forEach(function (this: { tag: string }) {
    if (++n == 2) throw new Error("argv-this " + this.tag + arguments[0]);
    return "s" + this.tag + arguments[0];
  }, ctx);
} catch (e) {
  after("argv-this", e);
}

// a callback with a function-typed parameter
n = 0;
try {
  fc.forEach((g: () => number, k: string) => {
    if (++n == 2) throw new Error("fnparam " + g());
    return new P(g(), "f");
  });
} catch (e) {
  after("fnparam", e);
}
n = 0;
try {
  fc.forEach(function (this: { tag: string }, g: () => number) {
    if (++n == 2) throw new Error("fnparam-this " + this.tag + g());
    return [g(), this.tag];
  }, ctx);
} catch (e) {
  after("fnparam-this", e);
}

let total = 0;
c.forEach((v) => {
  total += v;
  return new P(v, "k");
});
console.log("total", total, c.size);
