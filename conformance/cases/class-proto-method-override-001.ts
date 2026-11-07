// A method replaced on the class prototype after instances exist is
// what [[Get]] finds for every call spelling: the typed call, the any
// lane, and a call through the prototype itself.
class C {
  m() {
    return 1;
  }
  n(x: number) {
    return x + 1;
  }
}
const c = new C();
console.log(c.m(), c.n(1));
(C.prototype as any).m = () => 8;
console.log(c.m());
console.log((c as any).m());
console.log((C.prototype as any).m());
console.log(new C().m());
// `n` was not touched: it still answers the class's body
console.log(c.n(1));
