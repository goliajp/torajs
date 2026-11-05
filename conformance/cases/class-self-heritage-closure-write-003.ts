// a write of the class's own name in a parameter default of a closure
// made in the heritage: the default is evaluated in the closure's
// parameter scope, which sees the class binding (ECMA-262 §10.2.11).
// Called after the class exists, the write meets the immutable inner
// binding and raises a TypeError; called while the heritage is still
// evaluating, it raises the ReferenceError of the uninitialized binding
let saved: any;
function later(f: any): any {
  saved = f;
  return class {};
}
class K extends later(((a: any = (K = 1 as any)) => a) as any) {}
try {
  saved();
  console.log("no throw");
} catch (e: any) {
  console.log(e.constructor.name);
}
console.log(saved(2), typeof K);

function early(f: any): any {
  try {
    f();
  } catch (e: any) {
    console.log("early", e.constructor.name);
  }
  return class {};
}
class J extends early(((a: any = (J = 1 as any)) => a) as any) {}
console.log(typeof J);
