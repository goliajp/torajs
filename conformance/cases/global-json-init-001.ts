// A top-level `const v: any = JSON.parse(text)` that a function body
// reads is a data global: the declaration stores the parsed value into
// the global's slot, so a named function, a method, a generator, an
// async function, an accessor and a static method all read that value,
// whether they print it or store it into a field.

const v: any = JSON.parse('"s"');
const n: any = JSON.parse("7");
const o: any = JSON.parse('{"k":3}');

class A {
  x: number = 1;
  m() {
    this.x = v;
  }
}
function f(a: A) {
  a.x = v;
}
function show() {
  console.log(v, n + 1, o.k);
}

const a = new A();
f(a);
console.log(a.x);
const b = new A();
b.m();
console.log(b.x);
show();

class C {
  static k() {
    return v;
  }
  get z() {
    return o;
  }
}
function* g() {
  yield v;
  yield n;
}
async function h(a: A) {
  a.x = n;
  return o.k;
}
console.log([...g()], C.k(), new C().z.k);
const c = new A();
h(c).then((r) => console.log(c.x, r));
