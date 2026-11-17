// An undefined object cast to any, stored into an any field, reads back
// as undefined through every consumer.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
type Box = { v: any };
function tf(x: Foo | undefined): string { return x === undefined ? "U" : x === null ? "N" : String(x.x); }
function ta(x: any): string { return x === undefined ? "U" : x === null ? "N" : typeof x; }
const o = mko(no);
const r: Box = { v: o as any };
const b: Foo | undefined = r.v;
const c = r.v as Foo | undefined;
const d = r.v as Foo;
const { v } = r;
const arr: any[] = [r.v];
const m = new Map<string, any>(); m.set("k", r.v);
console.log("A", b === undefined, typeof b, b?.x, tf(b));
console.log("B", c === undefined, typeof c, c?.x, tf(c), tf(r.v));
console.log("C", d === undefined, typeof d, ta(d));
console.log("D", ta(v), r.v ?? "dflt", String(r.v), `${r.v}`, r.v ? "t" : "f", r.v instanceof Foo);
console.log("E", JSON.stringify(r), JSON.stringify(arr), ta(arr[0]), ta(m.get("k")), Object.keys(r).join());
const back: (Foo | undefined)[] = [r.v]; console.log("F", back[0] === undefined, typeof back[0]);
let w: Foo | undefined = new Foo(9); w = r.v; console.log("G", w === undefined, w?.x);
