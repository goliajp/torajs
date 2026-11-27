// the same at the top level, the any side writing a fraction in place
function tot(a: number[]): number { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s; }
const a = [7, 8, 9];
const h: any = a;
h[0] = 2.5;
const c = [...a];
console.log(tot(c));
