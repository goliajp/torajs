// undefined stored by fill into an any[] reads back as undefined, null as null
function f(): undefined {
  return undefined;
}
function g() {}
const show = (xs: any[]) => console.log(xs.length, xs[0] === undefined, xs[1] === null, typeof xs[0]);
const a: any[] = [1, 2];
a.fill(undefined);
show(a);
const b: any[] = [1, 2];
b.fill(void 0);
show(b);
const c: any[] = [1, 2];
c.fill(f());
show(c);
const d: any[] = [1, 2];
d.fill(g());
show(d);
const e: any[] = [1, 2];
e.fill(null);
console.log(e[0] === null, e[1] === undefined, typeof e[1]);
