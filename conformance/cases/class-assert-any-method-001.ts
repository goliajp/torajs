// a method called on an `any` value asserted to a class reads the value's
// own member: an object of no class, an instance of the class, an
// instance of another class with the same method
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
class R {
  get(): number {
    return 7;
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
console.log(f(new R()));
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
