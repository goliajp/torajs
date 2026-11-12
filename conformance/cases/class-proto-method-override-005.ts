// A class evaluated more than once (in a function body, in a loop
// body) has a new prototype on each evaluation; a method replaced on
// one evaluation's prototype is what that evaluation's instances
// find, and only theirs.
function make() {
  class U {
    m() {
      return "U";
    }
  }
  return U;
}
const U1 = make();
const u1 = new U1();
console.log(u1.m());
(U1.prototype as any).m = () => "U1x";
console.log(u1.m(), new U1().m(), (u1 as any).m());
const U2 = make();
console.log(new U2().m());
for (let i = 0; i < 3; i++) {
  class L {
    m() {
      return "L" + i;
    }
  }
  const l = new L();
  if (i === 1) {
    (L.prototype as any).m = () => "patched";
  }
  console.log(l.m());
}
