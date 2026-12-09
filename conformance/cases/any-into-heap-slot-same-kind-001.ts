// An `any` value of the slot's own kind, or `undefined` / `null`, stored
// into a slot of a single heap type (an object literal member, a return,
// a class field, an object field) is that same value when read back.
type LitM = { m: Map<string, number> };
type LitD = { t: Date };
class SetBox {
  s: Set<number> = new Set<number>();
  put(v: any) { this.s = v; }
}
class MapBox { m: Map<string, number> = new Map<string, number>(); }
function retMap(v: any): Map<string, number> { return v; }
function retDate(v: any): Date { return v; }
function retProm(v: any): Promise<number> { return v; }

const one = JSON.parse("[0]").length === 1;
const m1 = new Map<string, number>([["a", 1]]);
const wm1: any = one ? m1 : null;
const lit: LitM = { m: wm1 };
console.log("lit map", lit.m === m1, lit.m.size, lit.m.get("a"));
const d5 = new Date(5);
const wd5: any = one ? d5 : null;
const litD: LitD = { t: wd5 };
console.log("lit date", litD.t === d5, litD.t.getTime());
const rm = retMap(m1);
console.log("ret map", rm === m1, rm.size, rm.get("a"));
const d7 = new Date(7);
const rd = retDate(d7);
console.log("ret date", rd === d7, rd.getTime());
const s2 = new Set<number>([1, 2]);
const sb = new SetBox();
sb.put(s2);
console.log("method field set", sb.s === s2, sb.s.size, sb.s.has(2));
const o: { t: Date } = { t: new Date(0) };
const d9 = new Date(9);
const wd: any = one ? d9 : null;
o.t = wd;
console.log("object field date", o.t === d9, o.t.getTime());
const m3 = new Map<string, number>([["a", 3]]);
const wm: any = one ? m3 : null;
const mb = new MapBox();
mb.m = wm;
console.log("class field map", mb.m === m3, mb.m.size, mb.m.get("a"));

type LitU = { m: Map<string, number> | undefined };
class BoxU { m: Map<string, number> | undefined = new Map<string, number>(); }
function retU(v: any): Map<string, number> | undefined { return v; }
const u: any = JSON.parse("[]")[0];
const lu: LitU = { m: u };
const ru = retU(u);
const bu = new BoxU();
bu.m = u;
console.log("undefined", lu.m === undefined, ru === undefined, bu.m === undefined, typeof lu.m, typeof ru, typeof bu.m);

type LitN = { m: Map<string, number> | null };
class BoxN { m: Map<string, number> | null = new Map<string, number>(); }
function retN(v: any): Map<string, number> | null { return v; }
const n: any = JSON.parse("null");
const ln: LitN = { m: n };
const rn = retN(n);
const bn = new BoxN();
bn.m = n;
console.log("null", ln.m === null, rn === null, bn.m === null, typeof ln.m, typeof rn, typeof bn.m);

const p4 = Promise.resolve(4);
const rp = retProm(p4);
console.log("ret promise", rp === p4);
rp.then((x) => console.log("then", x));
