// A class evaluated after a method was written onto its parent's
// prototype inherits the written method: the new evaluation's
// prototype sits below the one the write reached (§10.1.8.1).
class A {
  m() {
    return "A";
  }
}
function make() {
  return class U extends A {};
}
function makeOwn() {
  return class V extends A {
    m() {
      return "V";
    }
  };
}
(A.prototype as any).m = () => "A2";
const u = new (make())();
console.log(u.m(), (u as any).m());
const v = new (makeOwn())();
console.log(v.m(), (v as any).m());
for (let i = 0; i < 2; i++) {
  class L extends A {}
  const l = new L();
  console.log(l.m(), (l as any).m());
}
