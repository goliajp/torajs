// §25.5.2.4 step 10: a BigInt anywhere in the value makes
// JSON.stringify throw a TypeError, and the throw leaves the call at
// once (§25.5.2 propagates it with `?`). Each section below reaches
// the walk through a different spelling of the argument; the catch
// right around the call has to be the one that receives it, so the
// try blocks hold nothing else that could notice a pending throw.

// A: a member read
const oa = { xs: [1n] };
let a = "no-throw";
try {
  JSON.stringify(oa.xs);
} catch (e) {
  a = "caught " + (e instanceof TypeError);
}
console.log("A", a);

// B: an element read
const rows = [[1n]];
let b = "no-throw";
try {
  JSON.stringify(rows[0]);
} catch (e) {
  b = "caught " + (e instanceof TypeError);
}
console.log("B", b);

// C: a binding that may hold undefined
const u: bigint[] | undefined = process.argv.length > 99 ? undefined : [2n];
let c = "no-throw";
try {
  JSON.stringify(u);
} catch (e) {
  c = "caught " + (e instanceof TypeError);
}
console.log("C", c);

// D: with a gap, on the same spellings and on a struct
const od = { xs: [1n] };
let d = "no-throw";
try {
  JSON.stringify(od.xs, null, 2);
} catch (e) {
  d = "caught " + (e instanceof TypeError);
}
console.log("D", d);
const s = { a: 1n, t: "x" };
let ds = "no-throw";
try {
  JSON.stringify(s, null, "--");
} catch (e) {
  ds = "caught " + (e instanceof TypeError);
}
console.log("D struct", ds);

// D2: an object space converted by its valueOf, many times over
const od2 = { xs: [1n] };
let d2 = 0;
for (let i = 0; i < 1000; i++) {
  try {
    JSON.stringify(od2.xs, null, { valueOf() { return 2; } } as any);
  } catch (e) {
    d2++;
  }
}
console.log("D2", d2);

// E: inside a function, caught by the caller
const oe = { xs: [1n] };
function e1(): string {
  const r = JSON.stringify(oe.xs);
  console.log("E reached");
  return r;
}
let e = "no-throw";
try {
  e1();
} catch (x) {
  e = "caught " + (x instanceof TypeError);
}
console.log("E", e);

// F: a toJSON hook whose answer holds the BigInt
const fa = { toJSON(): any { return [1n]; } };
let f = "no-throw";
try {
  JSON.stringify(fa);
} catch (x) {
  f = "caught " + (x instanceof TypeError);
}
console.log("F any", f);
const fn = { toJSON(): any { return [2n]; } };
function f1(): number {
  JSON.stringify(fn);
  console.log("F fn reached");
  return 1;
}
let ff = "no-throw";
try {
  f1();
} catch (x) {
  ff = "caught " + (x instanceof TypeError);
}
console.log("F fn", ff);
const fb = { toJSON(): bigint { return 3n; } };
let fbr = "no-throw";
try {
  JSON.stringify(fb);
} catch (x) {
  fbr = "caught " + (x instanceof TypeError);
}
console.log("F bigint", fbr);
const fo = { toJSON(): { a: bigint } { return { a: 4n }; } };
let fobr = "no-throw";
try {
  JSON.stringify(fo);
} catch (x) {
  fobr = "caught " + (x instanceof TypeError);
}
console.log("F obj", fobr);

// G: thrown and caught on every iteration
const og = { xs: [1n] };
let g = 0;
for (let i = 0; i < 1000; i++) {
  try {
    JSON.stringify(og.xs);
  } catch (x) {
    g++;
  }
}
console.log("G", g);

// H: a replacer made fresh on every call
const oh = { xs: [1n] };
const tag = process.argv.length > 99 ? "q" : "z";
let h = 0;
for (let i = 0; i < 1000; i++) {
  try {
    JSON.stringify(oh.xs, (k: string, v: any) => (k === tag ? 0 : v), 2);
  } catch (x) {
    h++;
  }
}
console.log("H", h);

// the value itself is still answered when nothing in it throws
const ok: number[] | undefined = process.argv.length > 99 ? undefined : [1, 2];
console.log("ok", JSON.stringify(ok), JSON.stringify(ok, null, 1));
