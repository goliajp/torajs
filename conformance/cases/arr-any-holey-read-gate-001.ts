// Element reads of `any[]` cells whose holes come from every writer that
// can leave one: the reads must answer undefined (or the prototype's
// value) for an absent index and the stored value for a present one.
function show(tag: string, a: any[]): void {
  let s = "";
  for (let i = 0; i < a.length; i++) s += String(a[i]) + (i in a ? "" : "?") + ",";
  console.log(tag, a.length, s, a[0], a[1], a[a.length - 1]);
}
function sum(a: any[]): any {
  let t: any = 0;
  for (let i = 0; i < a.length; i++) t = t + (a[i] === undefined ? 100 : a[i]);
  return t;
}
function build(): any[] {
  const out: any[] = [];
  out.push(1.5, "s", null, true, 7);
  return out;
}

const n0: any[] = new Array(3);
show("newArray", n0);
n0[0] = 1; n0[2] = "z";
show("newArray-filled", n0);
console.log("sum newArray", sum(n0));

const lit: any[] = [1, , 3];
show("literal", lit);
console.log("sum literal", sum(lit));

const g: any[] = build();
g.length = 8;
show("length-grow", g);
console.log("sum grow", sum(g));

const d: any[] = build();
delete d[1];
show("delete", d);
console.log("sum delete", sum(d));

const x: any[] = ["a", , "c"];
const cc: any[] = [0, , 2].concat(x);
show("concat", cc);
console.log("sum concat", sum(cc));

const sl: any[] = [, 1].slice();
show("slice", sl);

const fl: any[] = [[1, , 3], [, "b"]].flat();
show("flat", fl);
const sp: any[] = [1, , 3, , 5];
const removed: any[] = sp.splice(0, 3);
show("splice-removed", removed);
show("splice-rest", sp);

const dense: any[] = new Array(4);
for (let i = 0; i < 4; i++) dense[i] = i * 0.5;
show("dense-after-holes", dense);
console.log("sum dense", sum(dense));

(Array.prototype as any)[1] = "P";
(Array.prototype as any)[4] = 44;
show("proto newArray", new Array(3));
show("proto literal", lit);
show("proto grow", g);
show("proto delete", d);
show("proto concat", cc);
show("proto slice", sl);
show("proto flat", fl);
show("proto splice", removed);
console.log("proto forEach", (() => { let s = ""; lit.forEach((v: any, i: any) => s += i + "=" + v + ";"); return s; })());
console.log("proto map", lit.map((v: any) => v));
console.log("proto spread", [...lit]);
console.log("proto find", lit.find((v: any) => v === "P"), lit.findIndex((v: any) => v === undefined));
console.log("proto some", lit.some((v: any) => v === "P"), lit.every((v: any) => v !== undefined));
delete (Array.prototype as any)[1];
delete (Array.prototype as any)[4];
show("after proto", lit);
const s2: any[] = [3, , 1, , 2];
s2.sort();
show("sorted", s2);
console.log("spread holes", [...new Array(2)], [...cc].length);
