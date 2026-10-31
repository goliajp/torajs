// An `any` spread whose elements do not fit a typed rest parameter
// binds them as they are (§10.2.11), on the lanes that reach the
// function through its boxed entry: a `const` arrow, a function
// expression, a value held as `any`, and `apply` on a function that
// reads `arguments`.
const mixed: any = ["a", 1];

const ca = (...xs: number[]) => xs.length + " " + typeof xs[0];
console.log(ca(...mixed));
console.log(ca(1, 2));
console.log(ca());

const fe = function (...xs: number[]) {
  return arguments.length + " " + typeof xs[0];
};
console.log(fe(...mixed));
console.log(fe(3));

function ra(...xs: number[]) {
  return arguments.length + " " + xs.length + " " + typeof xs[0] + " " + arguments[0];
}
console.log(ra(...mixed));
console.log(ra.apply(null, mixed));
const g: any = ra;
console.log(g(...mixed), "/", g("b", 2));

function rb(...xs: number[]) {
  let s = 0;
  for (const x of xs) s += typeof x === "number" ? x : 100;
  return xs.length + " " + s;
}
const h: any = rb;
console.log(h(...mixed), "/", h("c"), "/", h(4, 5));
console.log(rb(4, 5));

const k: any = ca;
console.log(k("d", 4));

function rc(h0: string, ...xs: number[]) {
  return h0 + xs.length + typeof xs[0];
}
console.log(rc("x", ...mixed));
