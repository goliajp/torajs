// Unrelated classes with one method name, some rows reading
// `arguments` and some not, called through a receiver typed as one
// class while it holds another.
class P {
  m(a: number) {
    return "P" + a;
  }
}
class Q {
  m(a: number) {
    return "Q" + arguments.length + ":" + a + ":" + arguments[1];
  }
}
class R {
  m(a: number) {
    return "R" + a;
  }
}
class S {
  m(a: number) {
    return "S" + arguments.length + ":" + a;
  }
}
function viaP(p: P) {
  return p.m(1) + " " + p.m(2, 3);
}
function viaQ(q: Q) {
  return q.m(4) + " " + q.m(5, 6);
}
function viaS(s: S) {
  return s.m(7) + " " + s.m(8, 9);
}
console.log(viaP(new P()));
console.log(viaP(new Q()));
console.log(viaP(new R()));
console.log(viaP(new S()));
console.log(viaQ(new Q()));
console.log(viaQ(new P()));
console.log(viaS(new S()));
console.log(viaS(new R()));
