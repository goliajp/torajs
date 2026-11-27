// The routes a caught array takes after its catch parameter binds it:
// thrown on to an outer catch, rejected into an outer catch, through
// `finally`, reassigned, captured, escaping, under other spellings of
// the type, and beside same-named bindings.
//
// `catch (e: T)` with a T other than `any` / `unknown` is no
// TypeScript (TS1196); tr takes the annotation as the slot's type and
// raises a TypeError where the binding is made for an array whose
// elements the type does not describe. bun strips the annotation and
// binds it, so the `.expected` lines "outer typed true", "outer true 1"
// and " finally rejected true" differ from bun (bun runs the inner
// catch: "inner ran 1" twice and "caught 1 finally").

function same(a: any, b: any): boolean {
  return a === b;
}
function sum(x: number[]): number {
  let s = 0;
  for (const v of x) s += v;
  return s;
}

const src = [1, 2];
try {
  try { throw src; } catch (e: number[]) { e.push(3); throw e; }
} catch (e2: number[]) {
  console.log("rethrown", same(e2, src), e2.length, sum(e2));
}

const bad: any = ["x"];
try {
  try { throw bad; } catch (e: number[]) { console.log("inner ran", e.length); }
} catch (err: Error) {
  console.log("outer typed", err instanceof TypeError);
}
try {
  try { throw bad; } catch (e: number[]) { console.log("inner ran", e.length); }
} catch (err) {
  console.log("outer", err instanceof TypeError, bad.length);
}

function fin(v: any): string {
  let log = "";
  try {
    try { throw v; } catch (e: number[]) { log += "caught " + e.length; } finally { log += " finally"; }
  } catch (err) {
    log += " rejected " + (err instanceof TypeError);
  }
  return log;
}
console.log(fin([1, 2]));
console.log(fin(["a"]));

const local: number[] = [4, 5];
try { throw [9]; } catch (e: number[]) {
  e = [1.5, 2];
  console.log("reassigned", sum(e));
  e = local;
  e.push(6);
  console.log("reassigned local", same(e, local), local.length, sum(e));
}

const fns: (() => number)[] = [];
const cap = [10, 20];
try { throw cap; } catch (e: number[]) { fns.push(() => e[0] + e.length); }
cap[0] = 11;
console.log("captured", fns[0]());

function leak(xs: number[]): number[] {
  try { throw xs; } catch (e: number[]) { return e; }
}
const lx = [1];
console.log("returned", same(leak(lx), lx));
const holder = { f: [0] };
const outer: number[][] = [];
const ex = [7, 8];
try { throw ex; } catch (e: number[]) { holder.f = e; outer.push(e); }
ex.push(9);
console.log("escaped", same(holder.f, ex), same(outer[0], ex), holder.f.length, sum(outer[0]));

type Nums = number[];
const sp = [1, 2];
try { throw sp; } catch (e: Array<number>) { console.log("Array<number>", same(e, sp), sum(e)); }
try { throw sp; } catch (e: Nums) { console.log("alias", same(e, sp), sum(e)); }
try { throw sp; } catch (e: ReadonlyArray<number>) { console.log("ReadonlyArray", same(e, sp), e[0] + e[1]); }
const nest = [[1], [2, 3]];
try { throw nest; } catch (e: number[][]) { console.log("number[][]", same(e, nest), e[1][1] + 1); }

function names(): void {
  const a = [1, 2];
  const b = ["p", "q"];
  try { throw a; } catch (e: number[]) { console.log("same name number[]", same(e, a), sum(e)); }
  try { throw b; } catch (e: string[]) { console.log("same name string[]", same(e, b), e[0] + e[1]); }
  {
    const e: number[] = [3, 4];
    console.log("block let", sum(e), e[0] * 2);
  }
}
names();
const tn = [7, 8];
try { throw tn; } catch (e: number[]) { console.log("top-level", same(e, tn), sum(e)); }
{
  const e: number[] = [9, 10];
  console.log("top-level block let", sum(e), e[1] - e[0]);
}
