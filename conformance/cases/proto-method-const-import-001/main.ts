// Object.prototype.isPrototypeOf exported from another module as an
// unannotated const and called through .call from a named function
import { p, has } from "./mod.ts";
class A {}
class B extends A {}
function f(c: any, o: any): boolean {
  return p.call(c.prototype, o);
}
console.log(f(A, new B()), f(B, new A()), f(A, 3), has.call({ x: 1 }, "x"));
