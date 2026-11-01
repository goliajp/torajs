// an array literal of bindings and arithmetic over them takes its
// element type from them (TS best common type), so a callback written
// inline on it is contextually typed by that element type and `map`
// answers a typed array: a binding holding the result is the array
// itself, not a copy of it
const v = 2;
let w = 2.5;
const s = "q";
let flag = true;
let nums: number[] = [];
const r = [v, v].map((x) => x * 2);
nums = r;
r.push(9);
console.log(nums.join(","), nums === r);
const r2 = [w, w + 1, w * 2].map((x) => x / 2);
nums = r2;
r2[0] = 100;
console.log(nums.join(","), nums === r2);
let strs: string[] = [s, s + "!"].map((x) => x + x.length);
const held = strs;
held.push("z");
console.log(strs.join("|"), strs === held);
console.log([flag, !flag, flag].filter((x) => x).length);
function scale(k: number) {
  const out = [k, k - 1, k % 2, k ** 2].map((x) => x * k);
  const alias: number[] = out;
  out.push(-1);
  return alias.join(",") + " " + (alias === out);
}
console.log(scale(3));
console.log([v, w].map((x) => x.toFixed(1)).join(","));
console.log([s, s].map((x) => x.toUpperCase()).join(","));
// an element of another type leaves the literal untyped
const anyv: any = "t";
console.log([v, anyv].map((x) => x + 1).join(","));
let q = 1;
q = JSON.parse("\"s\"");
console.log([q, q].map((x) => x + 1).join(","));
