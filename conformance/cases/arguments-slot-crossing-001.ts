// A receiver typed by a class whose method reads no `arguments` holds an
// unrelated class whose same-named method does: the call goes to the
// held instance's own method with the arguments it wrote.
class P {
  m(a: number, b: number) {
    return "P" + a + b;
  }
}
class S {
  m(b: number) {
    return "S" + arguments.length + ":" + b;
  }
}
class V {
  m(b: number) {
    return "V" + arguments.length + ":" + b + ":" + arguments[1];
  }
}
function viaP(p: P) {
  return p.m(1, 2);
}
console.log(viaP(new S()));
console.log(viaP(new V()));
console.log(viaP(new P()));
console.log(new S().m(3));
console.log(new V().m(4));
