// Replacing a method on one class's prototype changes neither an
// unrelated class nor a sibling that overrides it; a subclass instance
// that inherits the method finds the replacement on its parent's
// prototype.
class P {
  m() {
    return "P";
  }
}
class Q {
  m() {
    return "Q";
  }
}
class S extends P {}
class T extends P {
  m() {
    return "T";
  }
}
const p = new P();
const q = new Q();
const s = new S();
const t = new T();
console.log(p.m(), q.m(), s.m(), t.m());
(P.prototype as any).m = function (this: any) {
  return "P2:" + (this === s);
};
console.log(p.m(), q.m(), s.m(), t.m(), (s as any).m());
const asP: P = s;
console.log(asP.m());
