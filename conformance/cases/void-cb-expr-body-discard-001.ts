// A closure handed to a `=> void` position whose body returns a
// value: the value is discarded (and released) by the closure itself,
// for a plain function's parameter, a class field, an annotated
// binding and the builtin forEach, across every statement that can
// hold a `return`.
function each(xs: number[], f: (x: number) => void): void {
  for (let i = 0; i < xs.length; i++) f(xs[i]);
}
class C {
  cb: (n: number) => void;
  constructor(cb: (n: number) => void) { this.cb = cb; }
  go(n: number): void { this.cb(n); }
}

each([1, 2], (x) => console.log(x));
each([1, 2], (x) => [x, x]);
each([1, 2], (x) => "s" + x);
each([1, 2], (x) => x * 2);
each([3], (x) => { if (x > 2) return [x]; return "small"; });
each([4], (x) => { try { return [x]; } finally { console.log("finally", x); } });
each([5, 6], (x) => {
  switch (x) {
    case 5: return "five";
    default: console.log("default", x); return [x];
  }
});
each([7], (x) => { for (let i = 0; i < 3; i++) { if (i == 1) { console.log("loop", x, i); return [i]; } } });

new C((n) => n + 1).go(1);
new C((n) => console.log("field", n)).go(2);
new C((n) => [n, n]).go(3);

const h: (n: number) => void = (n) => [n];
h(1);
let k: (n: number) => void = (n) => console.log("k", n);
k(2);
k = (n) => "s" + n;
k(3);

const xs = [1, 2, 3];
let acc = 0;
xs.forEach((x) => (acc = acc + x));
console.log(acc);
xs.forEach((x) => [x, acc]);
xs.forEach((x) => console.log("each", x));

let total = 0;
for (let i = 0; i < 100000; i++) {
  each([i], (x) => [x, x, x]);
  each([i], (x) => "v" + x);
  total = total + 1;
}
console.log(total);
