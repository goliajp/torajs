// An untyped function whose return is arithmetic on its parameters
// has no return type before a call says what the parameters are: `*`
// answers a BigInt for two BigInts and a Number for two Numbers
// (§6.1.6). Each call's instantiation names it — the same function
// called with Numbers and with BigInts answers each in its own type.

function scale(x, k) {
  return x * k;
}
const a = scale(6, 7);
const b = scale(6n, 7n);
console.log(a, typeof a, a + 1);
console.log(b, typeof b, b + 1n);
console.log(scale(1.5, 3), scale(0.1, 0.2), scale(-0, 5), scale(2 ** 53, 3));

// the non-numeric primitives convert to a Number (§7.1.4)
console.log(scale("3", 2), scale(true, 4), scale("x", 1));

// an `any` argument keeps the return `any`
const v: any = 5n;
const w: any = 3;
console.log(scale(v, 2n), scale(5, w));

// a BigInt beside a Number is a TypeError at run time (§6.1.6.1)
try {
  console.log(scale(1n, 2 as any));
} catch (e) {
  console.log(e instanceof TypeError);
}

function sub(a, b) {
  if (a > b) return a - b;
  return b - a;
}
console.log(sub(9, 4), sub(4n, 9n), sub(0.5, 2));

// recursion through the function's own call
function fact(n) {
  if (n <= 1) return 1;
  return n * fact(n - 1);
}
console.log(fact(10), fact(1.5));

// a generator and an async function return no product of their
// parameters: the iterator and the promise carry it
function* gen(x) {
  yield x * 2;
  return x * 3;
}
const it = gen(5);
console.log(it.next().value, it.next().value);
async function later(x, k) {
  return x * k;
}
later(3, 4).then((r) => console.log("later", r));
later(3n, 4n).then((r) => console.log("later", r));
