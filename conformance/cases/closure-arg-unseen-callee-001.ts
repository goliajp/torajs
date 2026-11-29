// A function argument whose parameters are typed otherwise than the
// slot's, handed to a function value whose declaration is not in
// sight: each call reads the argument in its own convention.
function pick() {
  return (n: number, f: (x: number) => number) => f(n);
}
console.log(pick()(1, (x) => x + 1));

const op = pick();
console.log(op(2, (x) => x * 10));

const fs = [pick()];
console.log(fs[0](3, (x) => x + 1));

console.log(pick()(4, (x: any) => x + 1));

function inc(x: any) {
  return x + 1;
}
console.log(pick()(5, inc));

function pickT<T>() {
  return (n: T, f: (x: T) => T) => f(n);
}
console.log(pickT<number>()(6, (x) => x + 1));

console.log(((n: number, f: (x: number) => number) => f(n))(7, (x) => x + 1));

console.log(pick()?.(8, (x) => x + 1));

function pickS() {
  return (s: string, f: (x: string) => string) => f(s);
}
console.log(pickS()("a", (x) => x + "b"));

let total = 0;
for (let i = 0; i < 100; i++) {
  total += pick()(i, (x) => x + 1);
}
console.log(total);
