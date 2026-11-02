// A receiver typed by a class whose method reads `arguments` holds an
// unrelated class whose same-named method does not: the held instance's
// method takes only the arguments the call wrote.
class P {
  m(b: number) {
    return "P" + arguments.length + ":" + b;
  }
}
class W {
  m(b: number) {
    return "W" + arguments.length + ":" + arguments[0];
  }
}
class S {
  m(a: number, b: number) {
    return "S" + a + b;
  }
}
function viaP(p: P) {
  return p.m(1);
}
function viaW(w: W) {
  return w.m(7);
}
console.log(viaP(new S()));
console.log(viaP(new P()));
console.log(viaW(new S()));
console.log(viaW(new W()));
console.log(new P().m(3));
