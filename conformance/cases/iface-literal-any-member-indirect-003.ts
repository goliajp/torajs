// a class-typed and an array-typed field of the parameter take an
// `any` member through a function value
interface P { a: number }
class C { a = 5 }
interface WC { t: C }
const ac: any = new C();
const gc = (w: WC) => w.t.a;
console.log(gc({ t: ac }));
const hc = { g: (w: WC) => w.t instanceof C };
console.log(hc.g({ t: ac }));
const arr: any = [{ a: 1 }, { a: 2 }];
interface WA { t: P[] }
const ga = (w: WA) => w.t[1].a + w.t.length;
console.log(ga({ t: arr }));
type Inner = { a: number; b: string };
const gi = (w: { t: Inner }) => w.t.b + w.t.a;
const vi: any = { a: 7, b: "x" };
console.log(gi({ t: vi }));
