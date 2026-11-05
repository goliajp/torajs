// an any value stored into a number[] parameter's element by
// destructuring, compound assignment, for-of, a closure, await and yield
function src(k: number): any {
  const t: any[] = [null, undefined, "3", ["a", "b"]];
  return t[k];
}
function d1(xs: number[]) { [xs[0], xs[1]] = src(3); }
const a = [1, 2]; d1(a);
console.log(a[0], typeof a[0], a[1]);
function d2(xs: number[]) { ({ q: xs[0] } = { q: src(2) }); }
const b = [1, 2]; d2(b);
console.log(b[0], typeof b[0]);
function d3(xs: number[]) { xs[0] += src(2); }
const c = [1, 2]; d3(c);
console.log(c[0], typeof c[0]);
function d4(xs: number[]) { for (xs[0] of src(3)) {} }
const d = [1, 2]; d4(d);
console.log(d[0], typeof d[0]);
function d5(xs: number[]) { const f = () => { xs[1] = src(2); }; f(); }
const e = [1, 2]; d5(e);
console.log(e[1], typeof e[1]);
async function d6(xs: number[]) { xs[0] = await Promise.resolve(src(2)); }
const g = [1, 2];
d6(g).then(() => console.log(g[0], typeof g[0]));
function* d7(xs: number[]) { xs[0] = yield 1; }
const h = [1, 2]; const it = d7(h); it.next(); it.next(src(2));
console.log(h[0], typeof h[0]);
