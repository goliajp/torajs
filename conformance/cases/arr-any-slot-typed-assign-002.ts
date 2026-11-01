// a fresh array whose elements the compiler holds as `any` (a map over
// an array of bindings, whose callback takes its element untyped)
// assigned into a binding typed `number[]` / `string[]`: global, local,
// inside an object literal's method and setter
let nums: number[] = [];
let strs: string[] = [];
const v = 2;
nums = [v, v].map((x) => x * 2);
console.log(nums.join(","));
let w = 2.5;
nums = [w, 1].map((x) => x);
nums.push(7);
console.log(nums.join(","), nums.length);
function scale(k: number) {
  let local: number[] = [];
  local = [k, k + 1].map((x) => x * k);
  return local.reduce((a, b) => a + b, 0);
}
console.log(scale(3));
const s = "q";
strs = [s, s].map((x) => x + "!");
console.log(strs.join("|"));
const lit = {
  _a: [1, 2],
  m(k: number) {
    nums = this._a.map((x) => x * k);
  },
  set t(k: number) {
    const a = [k, k];
    nums = a.map((x) => x * this._a.length);
  },
};
lit.m(5);
console.log(nums.join(","));
lit.t = 3;
console.log(nums.join(","));
