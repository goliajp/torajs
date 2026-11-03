// an array that takes an `any` element and is also held by another
// binding or read inside a function: every holder sees the value given
const a = [1, 2];
const alias = a;
alias.push("x" as any);
console.log(a.length, a[2], typeof a[2]);
let b = [3, 4];
let c = [0];
c = b;
c[0] = null as any;
console.log(b[0], c[0], b === c);
const g = [7, 8];
function put(v: any) {
  g[1] = v;
}
put(undefined);
console.log(g[1], g.length, typeof g[1]);
put("w");
console.log(g.join("-"));
const plain = [1, 2, 3];
plain[1] = 9;
plain.push(4);
console.log(plain.join(","), plain[0] + plain[3]);
