// One class method read through `arguments` from two direct call
// sites that write different argument counts: each call sees the
// values it wrote, and a slot it did not write reads undefined.
class Q {
  m(a: number) {
    return "Q" + arguments.length + arguments[0] + arguments[1];
  }
}
const q = new Q();
console.log(q.m(3));
console.log(q.m(5, 4));
