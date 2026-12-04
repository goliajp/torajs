// A declared function whose value leaves the typed world other than
// through a call of its own: handed to a user function, returned,
// stored in a field, or picked by a conditional. Whoever holds the
// function object may call it with any value, and §10.2.1.3 binds the
// argument as it is, so `typeof` answers the type of what was passed.

function f(x: number): number {
  console.log("f", x, typeof x);
  return 1;
}
function g(x: number): number {
  console.log("g", x, typeof x);
  return 2;
}
function t(x: string): number {
  console.log("t", x, typeof x);
  return 3;
}

function ap(fn: any, v: any) {
  return fn(v);
}
console.log(ap(f, "7"));
console.log(ap(f, new Map([[1, 2]])));

function apTyped(fn: (x: number) => number, v: any) {
  const a: any = fn;
  return a(v);
}
console.log(apTyped(f, "7"));

function mk() {
  return f;
}
const r: any = mk();
console.log(r("7"));

const o = { m: g, n: 0 };
const om: any = o.m;
console.log(om(true));

const c = process.argv.length > 100;
const same: any = c ? f : g;
console.log(same("7"));
const mixed: any = c ? t : f;
console.log(mixed(10n));

// direct calls keep the typed face
console.log(f(5) + g(6));
