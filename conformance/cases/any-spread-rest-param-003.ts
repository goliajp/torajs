// A module that installs a `Symbol.iterator` hook. An `any` spread
// into a typed rest parameter still walks only the iterator
// (§13.3.8.1): an array-like with no iterator throws, where
// `Array.from` itself walks it by `length` (§23.1.2.1 step 3).
function r(...xs: number[]): number {
  let s = 0;
  for (const x of xs) s += x;
  return s;
}
const o: any = { k: [3, 4] };
o[Symbol.iterator] = function () {
  let i = 0;
  const it = this.k;
  return {
    next: () => (i < it.length ? { value: it[i++], done: false } : { value: undefined, done: true }),
  };
};
console.log(r(...o));
const a: any = [1, 2];
console.log(r(...a));
const al: any = { length: 2, 0: 1, 1: 2 };
try {
  console.log(r(...al));
} catch (e) {
  console.log("array-like caught", e instanceof TypeError);
}
console.log(Array.from(al).length);
const n: any = 5;
try {
  console.log(r(...n));
} catch (e) {
  console.log("number caught", e instanceof TypeError);
}
