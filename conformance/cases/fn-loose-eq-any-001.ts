// A function compared with `==` / `!=` against an `any`: the same
// object is equal, another function and the nullish values are not.
const f = () => 1;
function g(): number {
  return 2;
}
let a: any = f;
let b: any = g;
let n: any = null;
let u: any = undefined;
let k: any = 3;
console.log(f == a, a == f, f != a);
console.log(g == b, b == g, g != b);
console.log(f == b, g == a, f != b);
console.log(f == n, g == u, n != f);
console.log(f == k, k == g);
function same(x: any): boolean {
  return g == x;
}
console.log(same(g), same(f), same(0));
