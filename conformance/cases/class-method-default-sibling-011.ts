// a body's own fractional default lands on a parameter another row keeps integral
class A {
  m(i: number, k = 2) {
    return i * k;
  }
}
class B {
  m(i: number, k = 2.5) {
    return i * k;
  }
}
function viaA(a: A) {
  return a.m(3);
}
let n = 0;
for (let i = 0; i < 4; i++) n += new A().m(i, 3);
console.log(viaA(new A()), viaA(new B()), n);
const mp = new Map<string, any>();
mp.set("b", new B());
console.log((mp.get("b") as A).m(4));
