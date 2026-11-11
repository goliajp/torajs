// a top-level binding an assertion out of `any` initializes holds
// whatever the box held, read from the top level and from a function
class Foo {
  v = 1;
}
const u: any = process.argv.length > 100 ? 1 : undefined;
const m = u as Map<string, number>;
const s = u as Set<number>;
const f = u as Foo;

console.log(m ?? "alone");
const picked = s ?? "picked";
console.log(picked, typeof picked);
console.log(s ?? 5, f ?? "no foo");
console.log((m ?? new Map<string, number>([["a", 1]])).size);

function takes(x: Map<string, number> | undefined): string {
  return x === undefined ? "undefined arg" : "map arg";
}
function uses(): void {
  console.log(takes(m));
  const xs: Map<string, number>[] = [m];
  console.log(xs[0] === undefined, typeof xs[0]);
  try {
    console.log(m.get("k"));
  } catch (e) {
    console.log("get", e instanceof TypeError);
  }
  try {
    console.log(s.size);
  } catch (e) {
    console.log("size", e instanceof TypeError);
  }
  console.log(m ?? "in fn", (f ?? new Foo()).v);
}
uses();

const box: any = new Map<string, number>([["k", 7]]);
const back = box as Map<string, number>;
const sbox: any = new Set<number>([1, 2]);
const sback = sbox as Set<number>;
function live(): void {
  console.log(back.get("k"), back.size, back?.size, back ?? "none");
  console.log(sback.has(2), sback?.size, typeof sback, sback === undefined);
}
live();
const n: any = null;
const nm = n as Map<string, number>;
console.log(nm === null, nm === undefined, typeof nm, nm ?? "null fallback", nm?.size);
