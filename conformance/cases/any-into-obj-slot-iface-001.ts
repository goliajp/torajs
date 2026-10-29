// A class instance and object literals of one shape handed to a
// parameter of an object type, declared or written in place, whose
// member is stored an `any` value. The check reruns with that member
// widened to `any`; what the first run let into the type is no part of
// the program the rerun checks.
class C {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
}

type V = { c: C };
function sv(o: V, v: any): void {
  o.c = v;
}
function sw(o: { c: C }, v: any): void {
  o.c = v;
}

const raw: any = JSON.parse('{"x": "s"}');

class K {
  c = new C(1);
}
const k1 = new K();
sv(k1, raw);
const k2 = new K();
sw(k2, raw);
console.log(k1.c === raw, k1.c.x, k2.c === raw, k2.c.x);

const o1 = { inner: { c: new C(2) } };
sv(o1.inner, raw);
const o2 = { inner: { c: new C(3) } };
sw(o2.inner, raw);
console.log(o1.inner.c === raw, o1.inner.c.x, o2.inner.c.x);

const arr = [{ c: new C(4) }, { c: new C(5) }];
sv(arr[0], raw);
sw(arr[1], raw);
console.log(arr[0].c.x, arr[1].c.x);

function mk() {
  return { c: new C(6) };
}
const m = mk();
sw(m, raw);
console.log(m.c === raw, m.c.x);
