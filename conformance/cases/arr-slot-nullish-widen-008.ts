// stores a first check refuses that widening the binding makes legal
const a = [1, 2];
a.push(null);
a.push(undefined);
console.log(a.length, a[2], a[3], a[2] === null);

var y = [1, 2];
y = ["a"];
console.log(y[0], y.length);

function sum(p: (number | null)[]): number {
  let s = 0;
  for (const v of p) s += v === null ? 100 : v;
  return s;
}
const nums: number[] = [1, 2];
console.log(sum(nums), sum([3, null]));
nums.push(4);
console.log(sum(nums));

function annotated() {
  const b: number[] = [];
  b.push(1);
  b.push(undefined);
  const c = b;
  c.unshift(null);
  return b.length + ":" + String(b[0]) + String(b[2]) + (c === b);
}
console.log(annotated());

function captured() {
  let s = ["x"];
  const t = () => s.push(null);
  t();
  return s.length + String(s[1]);
}
console.log(captured());

let flags = [true];
flags.push(null);
console.log(flags.length, String(flags[1]), flags[0] && true);
