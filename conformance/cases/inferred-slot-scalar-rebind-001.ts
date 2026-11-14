// A binding, an array element and an object literal field typed from
// their initializer, later stored a primitive of another type.

let r = 1 + 1;
r = 1n + 1n;
console.log(r, typeof r);

let flag = 2 > 1;
flag = "yes".length;
console.log(flag, typeof flag);

const xs = [1 + 1];
xs.push(1n + 1n);
xs.unshift("s");
console.log(xs.length, typeof xs[0], typeof xs[1], typeof xs[2]);

const ys = [1];
ys[0] = "s";
console.log(ys[0], typeof ys[0]);

const o = { v: 1 + 1, w: "w" };
o.v = 1n + 1n;
o.w = true;
console.log(String(o.v), typeof o.v, o.w, typeof o.w);

const nested = { inner: { n: 1 } };
nested.inner.n = "deep";
console.log(nested.inner.n);

function local() {
  let t = "a";
  t = 3 * 2;
  const zs = [true];
  zs.push(0);
  return [t, typeof t, zs.length, typeof zs[1]].join(" ");
}
console.log(local());
