// two import declarations request the same awaiting module: the second
// binds to what the first landed, and each binding still reads the value
// t's own initialization wrote after its awaits; the entry's class makes
// the entry wait from a run function of its own
import foo from "./t.ts";
import { x, y } from "./t.ts";
import { p } from "./t.ts";
import { q } from "./t.ts";

class Fail extends Error {}

function same(a: unknown, b: unknown): void {
  if (a !== b) {
    throw new Fail(String(a) + " !== " + String(b));
  }
}

same(foo, 42);
same(x, "named");
same(y, 39);
console.log(foo, x, y);
console.log(p instanceof Promise, q instanceof Promise);
console.log(Object.getPrototypeOf(p) === Promise.prototype);
console.log(await p, await q.catch((e: unknown) => "caught " + String(e)));
