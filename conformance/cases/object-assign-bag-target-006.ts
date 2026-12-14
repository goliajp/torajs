// forms that work today
const x: any = [1, 2];
const r = Object.assign(x, { b: 2 }, { c: "c" });
console.log(r.b, r.c, r.length, r === x);
const re = /a/;
const rr = Object.assign(re, { tag: "re" });
console.log((re as any).tag, rr === re, rr.test("a"));
const o = { a: 1, b: "x" };
const ro = Object.assign(o, { a: 2 });
console.log(ro.a, ro.b, ro === o);
const e = Object.assign({}, { a: 1 }, { b: 2 });
console.log(JSON.stringify(e));
console.log(typeof Object.assign(1, { a: 1 }));
class P { v = 1; }
const p = new P();
Object.assign(p, { v: 5 });
console.log(p.v);
const fz: any = Object.freeze([1]);
try { Object.assign(fz, { b: 1 }); console.log("no throw"); } catch (er: any) { console.log(er.constructor.name); }
const anyfn: any = function () {};
Object.assign(anyfn, { k: 1 });
console.log(anyfn.k);
try { Object.assign(null as any, { a: 1 }); } catch (er: any) { console.log(er.constructor.name); }
