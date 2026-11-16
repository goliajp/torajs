// An unset optional class field, an element read past the end, a find
// miss and a pop of an empty array stored into any fields are undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
class Holder { v?: Foo; }
function ta(x: any): string { return x === undefined ? "undef" : x === null ? "null" : typeof x; }
const h = new Holder();
type Box = { v: any; w: any };
const r: Box = { v: h.v, w: [new Foo(1)][3] };
const fs: Foo[] = [];
const r2: Box = { v: fs.find(f => f.x > 0), w: fs.pop() };
console.log("RESULT", ta(r.v), ta(r.w), ta(r2.v), ta(r2.w), JSON.stringify(r));
const back: Foo | undefined = r.v; console.log("B", back === undefined, back?.x);
