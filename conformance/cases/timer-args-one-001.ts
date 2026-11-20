// the arguments after the callback reach it, one or several, of any
// kind, on every run of an interval, and stay alive until it ran or was
// cleared
function show(tag: string): (...xs: any[]) => void {
  return (...xs: any[]) => {
    const shown = xs.map((x) => (typeof x === "number" && Object.is(x, -0) ? "-0" : x));
    console.log(tag, xs.length, JSON.stringify(shown));
  };
}
const o = { k: 1 };
setImmediate(show("i0"));
setImmediate(show("i1"), 7);
setImmediate(show("i2"), "s", o);
setImmediate(show("i3"), 1, "two", o);
setImmediate(show("zero"), 0);
setImmediate(show("negzero"), -0);
setImmediate(show("nan"), NaN);
setImmediate(show("null"), null);
setImmediate(show("str"), "a" + String(1));
setTimeout(show("t1"), 1, "s");
setTimeout(show("t2"), 1, o, 2);
function f(a: any, b: any) {
  console.log("f", a, b);
}
setImmediate(f.bind(null, 1), 2);
const px = new Proxy(f, {
  apply(target: any, thisArg: any, xs: any[]): any {
    console.log("proxy", xs.length);
    return target(xs[0], "p");
  },
});
setImmediate(px, 5);
let n = 0;
const iv = setInterval(
  (a: any, b: any) => {
    n++;
    console.log("interval", n, a.k, b);
    if (n === 3) clearInterval(iv);
  },
  1,
  o,
  "s",
);
let im: any = null;
im = setImmediate((a: any) => {
  console.log("self-cleared", a.v);
  clearImmediate(im);
}, { v: "imm" });
const never = setTimeout((x: any) => console.log("never", x.v), 1, { v: "b" });
clearTimeout(never);
