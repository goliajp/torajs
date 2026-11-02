// A generic hierarchy whose overridden method reads argument values:
// the vtable slot, `super`, a rebound method value and the elements of
// an array of the base type each hand the row every value its call
// wrote.
class A<T> {
  m(x: T) {
    let s = "A" + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += ":" + arguments[i];
    return s;
  }
}
class B<T> extends A<T> {
  m(x: T) {
    let s = "B" + arguments.length;
    for (let i = 0; i < arguments.length; i++) s += ":" + arguments[i];
    return s + " / " + super.m(x, x, x);
  }
}
const a: A<number> = new B<number>();
console.log(a.m(1, 2, 3, 4));
console.log(a.m(5));
const s: A<string> = new A<string>();
console.log(s.m("p", "q", "r"));
console.log(s.m("p"));
const f = a.m;
console.log(f.call(a, 6, 7, 8));
const all: A<number>[] = [new A<number>(), new B<number>()];
for (const e of all) {
  console.log(e.m(9, 8, 7));
  console.log(e.m(9));
}
