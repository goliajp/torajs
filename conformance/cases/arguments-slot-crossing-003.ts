// A receiver typed by a class whose method reads only `arguments.length`
// holds an unrelated class whose same-named method reads argument values,
// and the other way round: each held method sees the arguments its call
// wrote.
class P {
  m(b: number, c?: number) {
    return "P" + arguments.length + ":" + b;
  }
}
class Q {
  m(b: number, c?: number) {
    return "Q" + arguments.length + ":" + arguments[0] + ":" + arguments[1];
  }
}
function viaP(p: P) {
  return p.m(5) + " " + p.m(5, 6);
}
function viaQ(q: Q) {
  return q.m(7) + " " + q.m(7, 8);
}
console.log(viaP(new Q()));
console.log(viaP(new P()));
console.log(viaQ(new P()));
console.log(viaQ(new Q()));
console.log(new P().m(1));
console.log(new Q().m(2, 3));
