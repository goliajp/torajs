// A heap field read by name through the run-time copy of a spread of a
// reordered class value, for the families 019 leaves out: a nullable
// Map, a WeakRef, a bigint, a symbol, an ArrayBuffer and a Float64Array,
// each the cell the instance holds.

class B { v = 1 }
const keep = new B();
class N {
  mo: Map<string, number> | undefined = undefined;
  wr: WeakRef<B> = new WeakRef(new B());
  bi: bigint = 1n;
  sy: symbol = Symbol("n");
  ab: ArrayBuffer = new ArrayBuffer(1);
  fa: Float64Array = new Float64Array(1);
  y = 2;
}
class P {
  y = 3;
  fa: Float64Array = new Float64Array([1.5, 2.5]);
  ab: ArrayBuffer = new ArrayBuffer(3);
  sy: symbol = Symbol("p");
  bi: bigint = 4n;
  wr: WeakRef<B> = new WeakRef(keep);
  mo: Map<string, number> | undefined = new Map([["q", 7]]);
}

const n: N = new P();
type O = {
  mo: Map<string, number> | undefined; wr: WeakRef<B>; bi: bigint; sy: symbol;
  ab: ArrayBuffer; fa: Float64Array; y: number;
};
const o: O = n;
const d = { ...o, w: 1 };
d.mo?.set("r", 8);
d.fa[0] = 9.5;
console.log(d.mo?.get("q"), d.wr.deref() === keep, d.bi, d.sy.toString(), d.ab.byteLength, d.fa[1], d.y, d.w);
console.log(n.mo?.get("r"), n.fa[0]);
console.log(d.mo === n.mo, d.wr === n.wr, d.sy === n.sy, d.ab === n.ab, d.fa === n.fa);

// a nullable field holding nothing reads as nothing
const p2 = new P();
p2.mo = undefined;
const n2: N = p2;
const o2: O = n2;
const d2 = { ...o2 };
console.log(d2.mo === undefined, d2.y);
