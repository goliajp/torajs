// a closure made in a class's heritage and called while the heritage
// is still evaluating writes the class's own name before the class
// initializes it: PutValue checks the binding is initialized ahead of
// its mutability (§9.1.1.1.5 step 3 before step 5), so the write
// evaluates its value and raises a ReferenceError. Called after the
// class exists, an update, a destructuring write and a compound write
// that stores raise a TypeError; `||=` on the class reads it, finds it
// truthy and neither evaluates its value nor stores
//
// (ECMA-262 §13.15.2 evaluates the value before PutValue; bun 1.4.4
// raises without evaluating it, node evaluates it)
class Base {}
let pending: (() => void) | undefined = undefined;
function later(f?: () => void): any {
  if (f) pending = f;
  else if (pending) pending();
  return Base;
}
const seen: string[] = [];
function log(s: string): void {
  seen.push(s);
}
function probe(label: string, f: () => void): void {
  try {
    f();
    seen.push(label + " ok");
  } catch (e) {
    seen.push(label + " " + (e as Error).constructor.name);
  }
}
probe("during decl", () => {
  class K extends ((() => {
    K = (log("rhs decl"), 1) as any;
  })(),
  Base) {}
  void K;
});
probe("during expr", () => {
  const C = class K extends ((() => {
    K = (log("rhs expr"), 1) as any;
  })(),
  Base) {};
  void C;
});
probe("during update", () => {
  class K extends ((() => {
    // @ts-ignore
    K++;
  })(),
  Base) {}
  void K;
});
probe("after update", () => {
  class K extends later(() => {
    // @ts-ignore
    K++;
  }) {}
  later();
});
probe("after destructure", () => {
  class K extends later(() => {
    // @ts-ignore
    [K] = [1];
  }) {}
  later();
});
probe("after add", () => {
  class K extends later(() => {
    // @ts-ignore
    K += (log("rhs add"), 1);
  }) {}
  later();
});
probe("after or", () => {
  class K extends later(() => {
    // @ts-ignore
    K ||= (log("rhs or"), 1);
  }) {}
  later();
});
console.log(seen.join("\n"));
