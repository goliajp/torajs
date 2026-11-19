// Instance fields with initializers on subclasses of exotic builtins:
// each field is an own data property of the builtin instance.
class M extends Map<number, number> {
  x = 1;
  label = "m" + 2;
}
const m = new M([[1, 2]]);
console.log(m.size, m.get(1), m.x, m.label, Object.keys(m).join(","));

class S extends Set<string> {
  tag = "s";
}
const s = new S(["a", "b"]);
console.log(s.size, s.has("a"), s.tag);

class A extends Array<number> {
  kind = "list";
}
const a = new A(1, 2, 3);
console.log(a.length, a[2], a.kind, Object.keys(a).join(","));

class D extends Date {
  note = "d";
}
const d = new D(0);
console.log(d.getTime(), d.note);

class P extends Promise<number> {
  id = 7;
}
const p = new P((r) => r(5));
p.then((v) => console.log("then", v, p.id));

class R extends RegExp {
  hits = 0;
}
const r = new R("a+", "g");
console.log(r.source, r.flags, r.hits);

class N extends Number {
  unit = "kg";
}
const n = new N(3);
console.log(n.valueOf(), n.unit);

class B extends Boolean {
  why = "flag";
}
console.log(new B(true).valueOf(), new B(false).why);

class Str extends String {
  lang = "en";
}
const st = new Str("abc");
console.log(st.length, st.toUpperCase(), st.lang);

class WM extends WeakMap<object, number> {
  w = 1;
}
const key = {};
const wm = new WM([[key, 9]]);
console.log(wm.get(key), wm.w);

class WS extends WeakSet<object> {
  w = 2;
}
const ws = new WS([key]);
console.log(ws.has(key), ws.w);

class WR extends WeakRef<object> {
  w = 3;
}
console.log(new WR(key).deref() === key, new WR(key).w);

class FR extends FinalizationRegistry<number> {
  w = 4;
}
console.log(new FR(() => {}).w);

class U8 extends Uint8Array {
  w = 5;
}
const u = new U8(3);
console.log(u.length, u.w, Object.keys(u).join(","));

class F64 extends Float64Array {
  w = 6;
}
const f = new F64([1.5, 2.5]);
console.log(f[1], f.w);

// many instances: the initializers run on every construction
class Many extends Map<string, number> {
  title = "n" + 1;
  obj = { a: 1 };
}
let total = 0;
for (let i = 0; i < 10000; i++) {
  const x = new Many();
  total += x.title.length + x.obj.a;
}
console.log(total);
