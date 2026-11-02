// a nested array literal receiver, of literals or of typed bindings,
// types its inline callback's element too, so `map` answers a typed
// array that a typed binding shares rather than copies; a binding that
// holds an `any` value as it is keeps its own value in the callback
const v = 2;
let nums: number[] = [];
const r = [[1, 2], [3]].map((a) => a[0] + a.length);
nums = r;
r.push(9);
console.log(nums.join(), nums === r);
const r2 = [[v], [v, v + 1]].map((a) => a[a.length - 1] * 2);
nums = r2;
r2.push(8);
console.log(nums.join(), nums === r2);
const anyv: any = "5";
const n: number = anyv;
console.log([n, 1].map((x) => x + 1).join(), [[n]].map((a) => a[0] + 1).join());
let w: number = 1;
w = anyv;
console.log([w, w].map((x) => x + 1).join());
