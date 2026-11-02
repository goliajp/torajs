// A method several classes declare, where the base and the override
// both read argument values: every call lane (direct, `super`, the
// vtable slot) sees the arguments its call wrote.
class Base {
  m(a: number, b?: number) {
    let s = "B" + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += ":" + arguments[i];
    return s + " a=" + a + " b=" + b;
  }
}
class Sub extends Base {
  m(a: number, b?: number) {
    let s = "S" + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += ":" + arguments[i];
    return s + " a=" + a + " b=" + b + " | " + super.m(a) + " | " + super.m(a, b, a + b, 9);
  }
}
const b: Base = new Sub();
console.log(b.m(1, 2, 3));
console.log(b.m(4));
console.log(b.m(5, 6));
const base: Base = new Base();
console.log(base.m(1, 2, 3, 4, 5));
console.log(base.m(7));
const s = new Sub();
console.log(s.m(8, 9, 10));
console.log(s.m(11));
const all: Base[] = [new Base(), new Sub(), new Base()];
for (let i = 0; i < all.length; i++) {
  console.log(all[i].m(i, i + 1, i + 2));
  console.log(all[i].m(i));
}
