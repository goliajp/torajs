// a library's exported function imported under another name, and a
// local of the library's own spelling that holds a closure: the local
// is the callee, and an unhinted arrow handed to it is called through
// the local's own signature, in a function body and in a generator body
import { op as topOp } from "./lib.ts";
type F = (x: number) => number;
function pick(): (n: number, f: F) => number { return (n, f) => f(n); }
function user() {
  const op = pick();
  return op(1, (x) => x + 1);
}
function* gen() {
  yield 0;
  const op = pick();
  yield op(3, (x) => x * 2);
}
const g = gen();
g.next();
console.log(user(), g.next().value, topOp(2, (s) => s + "!"));
