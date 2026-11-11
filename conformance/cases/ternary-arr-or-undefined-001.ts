// A conditional choosing an array or undefined, in a position declared
// `T[] | undefined`: the array arm is the slot's array and the other
// arm its undefined, whichever runs.
function adders(n: number): ((x: number) => number)[] | undefined {
  return n > 0 ? [(x) => x + n] : undefined;
}
const fs = adders(2);
if (fs) console.log(fs[0](5));
console.log(adders(0));

const twice = (n: number): ((x: number) => number)[] | undefined =>
  n > 0 ? [(x) => x * n, (x) => x - n] : undefined;
const gs = twice(3);
if (gs) console.log(gs[0](4), gs[1](4), gs.length);
console.log(twice(-1) === undefined);

function nums(n: number): number[] | undefined {
  return n > 0 ? [n, n / 2] : undefined;
}
console.log(nums(0), nums(3));
const ns = nums(5);
if (ns) console.log(ns[1] + 1);

function words(s: string): string[] | undefined {
  return s.length === 0 ? undefined : [s, s + s];
}
console.log(words(""), words("ab"));

const flag = process.argv.length > 100;
const ls: number[] | undefined = flag ? [1] : undefined;
console.log(ls, typeof ls);
const ms: ((x: number) => number)[] | undefined = flag ? undefined : [(x) => x * 10];
if (ms) console.log(ms[0](7));
