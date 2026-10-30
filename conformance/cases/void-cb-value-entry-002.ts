// A value-returning closure in a `=> void` position: the function
// object's own faces (`call`, `apply`, `bind`, `String`, `name`), a
// capture of a class instance the closure and its builder both
// rewrite, a returned capture or parameter that its owner reads again,
// and async / generator literals.
class P {
  v: number;
  constructor(v: number) { this.v = v; }
  who(): string { return "P" + this.v; }
}
function each(f: () => void) { f(); }
function eachX(x: number[], f: (a: number[]) => void) { f(x); f(x); }
function faces(f: (x: number) => void) {
  f.call(null, 1);
  f.apply(null, [2]);
  f.bind(null, 3)();
  console.log(typeof f, f.length, String(f).length > 0, f.name === "" || typeof f.name === "string");
}
let seen: number[] = [];
faces((x) => { seen.push(x); return [x, x]; });
console.log("faces", seen.join(","));
function builder() {
  let p = new P(1);
  const out: string[] = [];
  each(() => { out.push(p.who()); p = new P(p.v + 10); return [p.v]; });
  p = new P(p.v + 100);
  each(() => { out.push(p.who()); return { k: p }; });
  console.log("box", out.join(","), p.v);
}
builder();
const kept = ["k1", "k2"];
for (let i = 0; i < 3; i++) each(() => kept);
console.log("kept", kept.join(","), kept.length);
const arg = [7, 8];
eachX(arg, (a) => a);
eachX(arg, (a) => { a.push(a.length); return a; });
console.log("arg", arg.join(","));
const cap = { s: "cs" };
for (let i = 0; i < 3; i++) each(() => cap);
console.log("cap", cap.s);
let ran: string[] = [];
each(async () => { ran.push("async"); return [1]; });
each(function* () { ran.push("gen-never"); yield 1; return [2]; });
console.log("ran", ran.join(","));
