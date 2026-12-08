// undefined stored by with into an any[] copy reads back as undefined
function f(): undefined {
  return undefined;
}
function g() {}
const xs: any[] = [1, 2, 3];
const a: any[] = xs.with(1, undefined);
const b: any[] = xs.with(1, f());
const c: any[] = xs.with(1, g());
const d: any[] = xs.with(1, null);
console.log(a[1] === undefined, b[1] === undefined, c[1] === undefined, typeof a[1]);
console.log(d[1] === null, d[1] === undefined, xs[1]);
