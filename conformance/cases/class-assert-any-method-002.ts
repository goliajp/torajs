// the single-owner form of class-assert-any-method-001: one class owns
// the method, so the call was rewritten to that class's body by name
// before any type was known
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
function f(a: any): number {
  return (a as P).get();
}
function g(a: any): number {
  const n = (a as any as P).get();
  return n * 2;
}
console.log(f({ get: () => 9 }));
console.log(f(new P()));
console.log(g({ get: () => 4 }), g(new P()));
const m = new Map<string, any>();
m.set("p", new P());
m.set("o", { get: () => 11 });
console.log((m.get("p") as P).get(), (m.get("o") as P).get());
try {
  f({});
} catch (e) {
  console.log(e instanceof TypeError);
}
