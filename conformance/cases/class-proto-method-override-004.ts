// A replacement that is not callable is a TypeError at the call
// (§13.3.6.2 EvaluateCall step 4), from the typed call and the any
// lane alike; a replacement written before any instance exists is
// already the answer for the first one.
class C {
  m() {
    return 1;
  }
}
class E {
  m() {
    return "E";
  }
}
(E.prototype as any).m = () => "early";
console.log(new E().m());
const c = new C();
(C.prototype as any).m = 5;
try {
  c.m();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  (c as any).m();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
