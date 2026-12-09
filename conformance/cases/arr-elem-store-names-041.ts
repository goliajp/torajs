// a function expression that reads this, stored into any[] by splice, fill, with and toSpliced, called with a receiver
const show = (fn: any) => {
  const o = { g: fn };
  const h = fn;
  console.log(o.g("p", 1), fn.call(7, "q", 2), fn.apply("s", ["r", 3]), h("t", 4));
};
const f = function (this: any, a: any, b: any) {
  return (this === undefined ? "u" : typeof this) + ":" + a + ":" + b;
};
const xs: any[] = [0, 0];
xs.splice(1, 0, f);
console.log(xs.length);
show(xs[1]);
const ys: any[] = [0, 0];
ys.fill(f, 1);
show(ys[1]);
const zs: any[] = [0, 0];
const ws = zs.with(1, f);
show(ws[1]);
const ts = zs.toSpliced(1, 0, f);
console.log(ts.length);
show(ts[1]);
