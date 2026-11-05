// A class type with heap fields holding an object of no class: an
// object that crossed by its type is read by name as it is, a number
// array the program never reads element by element included; an object
// through `any` holding the fields in another order, with one more, is
// the same object, and a write through the `any` name is judged by the
// read.

class B { v = 1 }
class H { y = 0; b: B = new B(); xs: number[] = []; f: () => number = () => 1 }

const ho: { b: B; y: number; xs: number[]; f: () => number } = { b: new B(), y: 5, xs: [1], f: () => 2 };
const h1: H = ho;
console.log(h1.y, h1.xs.length);

const a: any = { xs: [1.5], q: "q", f: () => 3, b: new B(), y: 1 };
const h: H = a;
console.log((h as any) === a, h.xs === a.xs, h.xs[0], h.f());
a.xs = [2.5, 3.5];
console.log(h.xs.length, h.xs[1]);
a.xs = ["s"];
console.log(h.xs.length);

const a2: any = { f: () => 3, xs: [1.5], q: "q", y: 1, b: new B() };
const h2: H = a2;
a2.f = 7;
console.log(typeof h2.f);
try { console.log(h2.f()); } catch (e) { console.log("E", (e as Error).constructor.name); }

const a3: any = { b: { v: 4 }, q: "q", xs: [1.5], y: 1, f: () => 3 };
const h3: H = a3;
console.log((h3 as any) === a3, h3.b.v);

const a4: any = { xs: ["s"], q: "q", y: 1, f: () => 3, b: new B() };
const h4: H = a4;
console.log(h4.xs.length, h4.f());
