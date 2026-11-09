// builtin statics stored in top-level bindings with a written function type
const assign: (t: any, src: any) => any = Object.assign;
const o: any = {};
assign(o, { k: 3 });
console.log(o.k);
const keys: (o: any) => string[] = Object.keys;
console.log(keys({ a: 1, b: 2 }).join(","));
const isArr: (v: any) => boolean = Array.isArray;
console.log(isArr([1]), isArr(3));
const mx: (...xs: number[]) => number = Math.max;
console.log(mx(1, 5, 3));
const js: (v: any) => string = JSON.stringify;
console.log(js({ a: [1, "x"] }));
let pf: (s: string) => number = parseFloat;
console.log(pf("4.5"));
function reads(): boolean {
  return isArr([]);
}
console.log(reads(), assign({}, { z: 1 }).z);
