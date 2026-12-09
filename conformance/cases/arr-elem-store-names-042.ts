// a function expression that reads this, bound to an any and stored into any[] by splice and fill
const g: any = function (this: any) {
  return this === undefined ? "u" : typeof this;
};
const xs: any[] = [0, 0];
xs.splice(1, 0, g);
const o = { g: xs[1] };
console.log(xs.length, o.g(), xs[1].call(7));
const ys: any[] = [0, 0];
ys.fill(g, 1);
const p = { g: ys[1] };
console.log(ys.length, p.g(), ys[1].call(7), ys[0] === g);
