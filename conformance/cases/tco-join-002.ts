// The left operand of `&&` / `||` / `??` / a comma in front of a
// strict tail call: when it decides the result, the return hands it
// back as it is (objects, strings, numbers, booleans, null, from a
// local, a parameter, a call or a typed expression), and when the
// call runs instead, a left operand the frame made is released before
// the frame goes. The chains are deep enough that a kept frame per
// round overflows the stack, and they run repeatedly so a leaked
// left operand would pile up.
const DEPTH = 200000;

function mk(tag: string, n: number): any {
  return { tag, n, list: [n, n + 1] };
}

// `&&`: the left side is truthy all the way down, then falsy at the
// bottom, where it is the answer
let ands: any = function (n: any, k: any): any {
  if (n === 0) return k.hit && "unreached";
  return mk("and", n) && ands(n - 1, k);
};
console.log(ands(DEPTH, { hit: 0 }), ands(DEPTH, { hit: "" }), ands(3, { hit: null }));

// `||`: a falsy left side all the way down, then a truthy object
// answer that is a fresh call's result, a local, or a parameter
let ors: any = function (n: any, how: any): any {
  if (n === 0) {
    const local = { how, kind: "local" };
    if (how === "call") return mk("or-call", 7) || ors(1, how);
    if (how === "local") return local || ors(1, how);
    return how || ors(1, how);
  }
  return (n % 2 === 0 ? "" : 0) || ors(n - 1, how);
};
for (const how of ["call", "local", "param"]) {
  const r = ors(DEPTH, how);
  console.log(how, typeof r === "object" ? JSON.stringify(r) : r);
}

// `??`: typed nullable left sides that are nullish down the chain and
// a string or a number at the bottom
function pick(n: number): string | undefined {
  return n === 0 ? "bottom-" + n : undefined;
}
let nul: any = function (n: any): any {
  const s: string | undefined = pick(n);
  return s ?? nul(n - 1);
};
let nulNum: any = function (n: any): any {
  const v: number | null = n === 0 ? 42.5 : null;
  return v ?? nulNum(n - 1);
};
console.log(nul(DEPTH), nulNum(DEPTH));

// comma: a fresh object and a fresh string on the left are discarded
// every round
let commas: any = function (n: any, acc: any): any {
  if (n === 0) return acc;
  return (mk("comma", n), "s" + n, commas(n - 1, acc - 1));
};
console.log(commas(DEPTH, 0));

// both sides taken, alternating, with the answer an object built at
// the bottom; strings flow back unchanged
let alt: any = function (n: any): any {
  if (n === 0) return mk("bottom", 0);
  if (n % 1000 === 1) return (n > 0 && alt(n - 1)) || "never";
  return n % 2 === 0 ? (n < 0 && "never") || alt(n - 1) : (n, alt(n - 1));
};
let total = 0;
for (let round = 0; round < 20; round++) {
  const r = alt(DEPTH);
  total += r.list.length + r.n;
}
console.log("alt", total, JSON.stringify(alt(5)));

// a throw at the bottom of a chain of short-circuit tail calls reaches
// the catch outside it
let thrower: any = function (n: any): any {
  if (n === 0) throw new Error("bottom " + n);
  return (n % 3 === 0 ? null : undefined) ?? (n < 0 || thrower(n - 1));
};
try {
  thrower(DEPTH);
} catch (e: any) {
  console.log("caught", e.message);
}
