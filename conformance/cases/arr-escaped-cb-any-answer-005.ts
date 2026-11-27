// map over an array of functions that an any alias filled with numbers:
// the product holds what the callback answers, whatever its kind
const q: any = [1, 2];
let m: (() => string)[] = [];
m = q as (() => string)[];
const r = m.map((f) => f);
console.log(typeof r[0], r.length, String(r[0]));
