// The prototype reached by other spellings: Object.getPrototypeOf, a
// typed write through `C.prototype`, Object.assign, Reflect.set and
// Object.defineProperty. `this` in the replacement is the instance.
class C {
  v = 3;
  m() {
    return 1;
  }
}
const c = new C();
(Object.getPrototypeOf(c) as any).m = () => 2;
console.log(c.m());
C.prototype.m = () => 3;
console.log(c.m());
Object.assign(C.prototype, {
  m() {
    return (this as any).v * 10;
  },
});
console.log(c.m());
Reflect.set(C.prototype, "m", () => 5);
console.log(c.m());
Object.defineProperty(C.prototype, "m", { value: () => 6 });
console.log(c.m(), (c as any).m());
