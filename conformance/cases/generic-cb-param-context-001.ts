// An unannotated arrow handed to a generic function takes each parameter
// type from the target function type: one naming a type parameter the
// other arguments fix, and one that names none.
function eachTwice<T>(v: T, f: (x: T, i: number) => void): void {
  f(v, 0);
  f(v, 1);
}
function mapIdx<T, U>(v: T, f: (x: T, i: number) => U): U {
  return f(v, 10);
}
function make() {
  return "mk";
}
const s: string = "ab";
eachTwice(s, (x, i) => {
  console.log(x, i + 1, x.length);
});
const arr = [1, 2];
eachTwice(arr, (x, i) => {
  console.log(x.length + i);
});
eachTwice("lit", (x, i) => {
  console.log(x.toUpperCase(), i);
});
// a type parameter only the argument's runtime type fixes
eachTwice(make(), (x, i) => {
  console.log(x, i * 2);
});
// inside a generic body, where the argument's type is the caller's own
// type parameter
function outer<U>(u: U): void {
  eachTwice(u, (x, i) => {
    console.log("outer", x, i);
  });
}
outer(7);
outer("s");
// the callback's result used
const label: string = "n";
const got = mapIdx(label, (x, i) => {
  return x + i;
});
console.log(got, got.length);
const n: number = 4;
const twice = mapIdx(n, (x, i) => {
  return [x, i];
});
console.log(twice[0] + twice[1], twice.length);
// nested generic calls, each arrow typed from its own call
const nested = mapIdx(n, (x, i) =>
  mapIdx(label, (y, j) => {
    return y + (x + i + j);
  }),
);
console.log(nested);
