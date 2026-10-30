// an object-literal accessor inherited through Object.create runs
// with the ORIGINAL receiver as `this` (§10.1.8.1 / §10.1.9.2), even
// though the literal's methods are typed against its own layout
const base = {
  a: 1,
  b: 0,
  get g() { return this.a + 10; },
  set s(v: number) { this.b = v * 2; },
  get self() { return this; },
};
const o: any = Object.create(base);
console.log(o.g);
o.a = 5;
console.log(o.g, base.g);
o.s = 4;
console.log(o.b, base.b, o.hasOwnProperty("b"), o.hasOwnProperty("s"));
console.log(o.self === o, base.self === base);
const deep: any = Object.create(o);
deep.a = 9;
console.log(deep.g, o.g);
console.log(Reflect.get(base, "g", { a: 100 }));
let total = 0;
for (let i = 0; i < 1000; i++) { o.a = i; total += o.g; }
console.log(total);
// a typed literal's accessor run against another value of the same
// literal type
function mk(a: number) { return { a: a, get g() { return this.a + 1; } }; }
const m1 = mk(1);
const m2 = mk(20);
console.log(Reflect.get(m1, "g", m2), Reflect.get(m1, "g"), m2.g);
