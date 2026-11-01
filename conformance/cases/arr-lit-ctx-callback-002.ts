// a map over an array literal of typed bindings, held in a binding and
// then assigned into a typed array binding, global and local: the
// callback takes the element type, so the binding holds a typed array
// and the assignment shares it
let nums: number[] = [];
let names: string[] = [];
let flags: boolean[] = [];
function fill(v: number) {
  const r = [v, v].map((x) => x * 2);
  nums = r;
  console.log(nums === r);
  const s = [v, v + 1].map((x) => "n" + x);
  names = s;
  const b = [v].map((x) => x > 1);
  flags = b;
  return r.length + s.length + b.length;
}
console.log(fill(2), nums.join(), names.join(), flags.join());
console.log(fill(1), nums.join(), names.join(), flags.join());
function local(v: number): string {
  let out: number[] = [1];
  for (let i = 0; i < 3; i++) {
    const m = [v, i].map((x) => x + 0.5);
    out = m;
  }
  return out.join() + "|" + out.length;
}
console.log(local(4));
let sum = 0;
for (let i = 0; i < 1000; i++) {
  const r = [i, i + 1].map((x) => x);
  nums = r;
  sum += nums[1];
}
console.log(sum, nums.join());
