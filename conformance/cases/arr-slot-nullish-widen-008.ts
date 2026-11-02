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

// every binding holding the array widens, the one it came from too
function aliased() {
  const b = [1];
  const c = b;
  c.push(null);
  c.unshift(undefined);
  return b.length + ":" + String(b[0]) + String(b[2]) + (c === b);
}
console.log(aliased());
let p = [2];
let q = [3];
q = p;
q.unshift(undefined);
console.log(p.length, String(p[0]), p === q, q.length);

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
