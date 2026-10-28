// an any value returned under a number return keeps undefined
function src(k: number) { const o: any = { a: 7, b: 2.5 }; return k === 0 ? o.missing : k === 1 ? o.a : o.b; }
function num(k: number): number { return src(k); }
const u = num(0);
console.log(u, typeof u, u === undefined, num(1), num(2), num(1) + num(2));
console.log(num(0) + 1, [num(0), num(1)].join("|"));
const box: any = num(0);
console.log(box, typeof box);
function viaLet(k: number): number { const r = num(k); return r; }
console.log(viaLet(0), viaLet(1));
function inner(): any { return undefined; }
function outer(): number { return inner(); }
console.log(outer());
