// One function array seen under two element types: an `F[]` handed to a
// binding, an assignment, a parameter, a return slot or a field typed
// with another function element type. A call through either view
// answers what the stored function returns, including an `any` function
// stored through the other view.
type F = (x: number) => number;
type G = (x: number) => unknown;
const tag: any = (x: any) => "t" + x;

const a: F[] = [(x: number) => x + 1];
const b: G[] = a;
console.log(b[0](1), a[0](1));
b.push(tag);
b[0] = tag;
console.log(a[0](1), a[1](2), b[1](3), a.length);

const c: F[] = [(x: number) => x * 2];
let d: G[] = [];
d = c;
console.log(d[0](2));
d.push(tag);
console.log(c[1](4), c.at(-1)!(5));

function useG(gs: G[]) {
  gs.unshift(tag);
  return gs[1](5);
}
const e: F[] = [(x: number) => x - 1];
console.log(useG(e), e[0](6), e[1](6));

const f: F[] = [(x: number) => x * 10];
function mkG(): G[] {
  return f;
}
const g = mkG();
g[0] = tag;
console.log(f[0](7), mkG()[0](8));

const h: F[] = [(x: number) => x / 2];
const o: { gs: G[] } = { gs: h };
o.gs.push(tag);
console.log(o.gs[0](3), h[1](3));

const nu: (F | undefined)[] = [undefined, (x: number) => x + 100];
const gu: (G | undefined)[] = nu;
gu[0] = tag;
const n0 = nu[0];
console.log(n0 ? n0(1) : "none", gu[1]!(1));
