// a conditional of a pointer and a nullish arm the slot spells is taken
// in every declared position (a return, an argument, a field store, an
// assignment), and one the asserted type does not spell is still taken
// by an `as` assertion or by a type variable an earlier argument bound
const far = process.argv.length > 99;
const near = !far;
const m = new Map<string, number>([["a", 1]]);

function ret(on: boolean): Map<string, number> | undefined {
  return on ? m : undefined;
}
console.log("return", ret(near)?.get("a"), ret(far) === undefined);

function size(x: Map<string, number> | null): number {
  return x === null ? -1 : x.size;
}
console.log("arg", size(near ? m : null), size(far ? m : null));

class H {
  f: Map<string, number> | undefined = undefined;
}
const h = new H();
h.f = near ? m : undefined;
console.log("field", h.f?.get("a"));
h.f = far ? m : undefined;
console.log("field", h.f === undefined);

let g: Map<string, number> | null = null;
g = near ? m : null;
console.log("assign", g?.size);

const c2 = (near ? m : undefined) as Map<string, number> | null;
console.log("cast", c2?.get("a"));

function pick<T>(a: T, b: T): T {
  return b;
}
console.log("generic", pick(m, far ? m : undefined) === undefined);
console.log("generic", pick(m, near ? m : undefined) === m);
