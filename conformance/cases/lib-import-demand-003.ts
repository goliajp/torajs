// a built-in export the program names only through `typeof` in a type:
// the query still reads that export's signature
import { format } from "node:util";
import { strictEqual } from "node:assert";
import { isDate } from "node:util/types";
import * as util from "node:util";

let f: typeof format | null = null;
console.log(f === null);
f = (...a: any[]) => "fmt:" + a.length;
console.log(f("%d", 1).toUpperCase());

function run(check: typeof strictEqual, a: number, b: number): string {
  check(a, b);
  return "checked " + a + " " + b;
}
console.log(run((x: unknown, y: unknown) => {}, 1, 2));

function pick(): typeof isDate {
  return (v: unknown) => v === 0;
}
console.log(pick()(0), pick()(1));

class Holder {
  fmt: typeof format = (...a: any[]) => a.join("|");
}
console.log(new Holder().fmt("a", 2));

type Fmt = typeof format;
const g: Fmt = (...a: any[]) => String(a.length);
console.log(g(1, 2, 3).length);

const k = (d: typeof isDate): boolean => d(new Date(0));
console.log(k((v: unknown) => v instanceof Date));

let h: typeof util.format | null = null;
console.log(h === null);

// a query in a type parameter's default, filled into an annotation
// that omits the argument
type Box<T = typeof format> = { f: T };
const b: Box = { f: (...a: any[]) => "box" + a.length };
console.log(b.f(1, 2));

class Slot<T = typeof isDate> {
  v: T | null = null;
}
let s: Slot = new Slot();
s.v = (v: unknown) => v === 1;
console.log(s.v(1));
