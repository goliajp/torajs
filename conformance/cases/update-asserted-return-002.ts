// A function declared to return `string` or `boolean` that returns a
// binding an update under `as any` stepped answers what the binding
// holds, a number (§13.4.2.1 - §13.4.5.1), not that value converted to
// the annotation: a parameter, a class method's parameter, a `let`.
function f(k: string): string {
  (k as any)++;
  return k;
}
console.log(typeof f("5"), f("5"));
class K {
  m(k: string): string {
    (k as any)++;
    return k;
  }
  static s(b: boolean): boolean {
    --(b as any);
    return b;
  }
}
console.log(typeof new K().m("7"), new K().m("7"));
console.log(K.s(true), typeof K.s(false));
function fromLet(): string {
  let k: string = "5";
  (k as any)++;
  return k;
}
console.log(typeof fromLet(), fromLet());
let a: string = "5";
(a as any)++;
const b: string = a;
console.log(typeof b, b);
function take(s: string): string {
  return typeof s;
}
console.log(take(a));
