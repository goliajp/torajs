// A method whose name has `__` inside it is a member like any other:
// an instance of another class stored at the class type runs its own
// method of that name, or reads its own field of that name.
class N {
  x = 1;
  a__b(): number {
    return this.x + 100;
  }
}
class P {
  x = 2;
  y = 7;
  a__b(): number {
    return this.x + this.y;
  }
}
class F {
  x = 3;
  a__b = (): number => 30;
}
const n: N = new P();
console.log("dunder", n.x, n.a__b());
const all: N[] = [new N(), new P(), new F()];
for (const v of all) console.log("each", v.x, v.a__b());
function f(v: N): number {
  return v.a__b();
}
console.log("param", f(new P()), f(new N()), f(new F()));
