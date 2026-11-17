// An undefined object cast to any and stored into a union field reads
// back as undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
type U = { v: Foo | number | undefined };
const o = mko(no);
const r: U = { v: o as any };
const x = r.v;
console.log("A", x === undefined, typeof x, JSON.stringify(r));
if (typeof x === "object") console.log("B", x.x); else console.log("B", x);
const f = r.v as Foo | undefined; console.log("C", f === undefined, f?.x);
