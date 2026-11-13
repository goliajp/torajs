// An object literal field initialized by a call to an untyped function,
// then written a call of the same function that answers another type.

function scale(x, k) {
  return x * k;
}

const o = { v: scale(1, 2) };
console.log(o.v, typeof o.v);
o.v = scale(1n, 2n);
console.log(String(o.v), typeof o.v);

function cat(a, b) {
  return a + b;
}

const p = { s: cat(1, 2), n: 0 };
p.s = cat("a", "b");
p.n = p.n + 1;
console.log(p.s, typeof p.s, p.n);
