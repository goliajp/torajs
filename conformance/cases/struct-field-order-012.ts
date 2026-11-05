// `in`, Object.hasOwn and Reflect.has on a class type that holds an
// instance of another class ask the instance itself: a key it has that
// the class does not declare is its own, and a deleted one is not.
class N {
  a = 0;
  x?: number = 1;
  y = 2;
}
class P {
  y = 7;
  x?: number = 5;
  a = 1;
  z = 3;
}
const p = new P();
delete p.x;
const n: N = p;
console.log("x" in n, "y" in n, "z" in n, "a" in n);
console.log(Object.hasOwn(n, "x"), Object.hasOwn(n, "y"), Object.hasOwn(n, "z"));
console.log(n.hasOwnProperty("z"), Reflect.has(n, "z"), Reflect.has(n, "x"));
const q = new N();
delete q.x;
const nq: N = q;
console.log("x" in nq, Object.hasOwn(nq, "x"), "y" in nq);
const m: N = new P();
console.log("x" in m, Object.hasOwn(m, "z"), Object.hasOwn(m, "w"));
