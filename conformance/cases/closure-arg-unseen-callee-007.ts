// A function argument of another face handed to a closure a generator
// body holds in a local: the generator keeps its locals on its own
// object, so the callee is read as a field of that object.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: string) => string) {
  return a("v" + n);
}
function pick(): Op {
  return (n, f) => f(n);
}
function maybe(b: boolean): Op | undefined {
  return b ? (n, f) => f(n) : undefined;
}

function* plain() {
  yield 0;
  const run = pick();
  yield run(1, (x) => x + 1);
  yield run(5, (x) => x * 3);
}
const a = plain();
a.next();
console.log(a.next().value, a.next().value);

// the local shares its name with a top-level function
function* shadow() {
  yield 0;
  const op = pick();
  yield op(1, (x) => x + 1);
}
const b = shadow();
b.next();
console.log(b.next().value, op(2, (s) => s + "!"));

// the local holds an arrow written in the body
function* arrow() {
  yield 0;
  const op = (n: number, f: F) => f(n);
  yield op(1, (x) => x + 1);
}
const c = arrow();
c.next();
console.log(c.next().value);

function* optional(on: boolean) {
  yield 0;
  const op = maybe(on);
  yield op?.(1, (x) => x + 1);
}
const d = optional(true);
const e = optional(false);
d.next();
e.next();
console.log(d.next().value, e.next().value);

// the local is handed on to another generator that calls it
function* inner(fn: Op) {
  const local = fn;
  yield local(2, (x) => x * 10);
}
function* outer() {
  const op = pick();
  yield op(1, (x) => x + 1);
  yield* inner(op);
}
const out: number[] = [];
for (const v of outer()) out.push(v);
console.log(out.join(","));
