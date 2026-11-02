// a primitive binding holding an `any` value as it is (`const n: number
// = anyv`) in an array literal receiver: the callback sees the value
// itself, and a map result stored into a typed array binding keeps it,
// shares the array and does not throw; a nested literal of such a
// binding is accepted, and a binding initialized with a read of a
// typed value keeps its typed lane
const anyv: any = "5";
const n: number = anyv;
console.log(typeof n, n, n + 1);
console.log([n, n].map((x) => x + 1).join(), [n, n].map((x) => x * 2).join());
console.log([n, n].map((x) => `${x}`).join(), [n, n].map((x) => typeof x).join());
console.log([n, n].map((x) => (x as any) === "5").join(), [n, n].filter((x) => x > 4).length);
console.log([n, n].reduce((a, x) => a + x, 0), [n, 2].map((x) => Math.max(x, 1)).join());
try {
  console.log([n, n].map((x) => x.toFixed(1)).join());
} catch (e) {
  console.log("threw", e instanceof TypeError);
}
let nums: number[] = [];
nums = [n, n].map((x) => x + 1);
console.log(nums[0], typeof nums[0], nums[1] + 1);
const r = [n, n].map((x) => x + 1);
nums = r;
r.push(7);
console.log(nums.join(), nums === r);
let w: number = 1;
w = anyv;
nums = [w, w].map((x) => x + 1);
console.log(nums.join(), typeof nums[1]);
const o: any = { v: "5" };
const f: number = o.v;
nums = [f, f].map((x) => x * 3);
console.log(nums.join(), [f, f].map((x) => x + 1).join());
class C {
  v: number = 0;
}
const c = new C();
c.v = anyv;
const g: number = c.v;
nums = [g, g].map((x) => x + 1);
console.log(nums.join(), typeof nums[0]);
console.log([n + 1, n + 1].map((x) => x * 2).join(), [[n + 1]].map((a) => a[0] + 1).join());
console.log([[n]].map((a) => a[0] + 1).join(), [[n, 1], [2]].map((a) => a.length + a[0]).join());
const xs: number[] = [1, 2];
const m: number = xs[0];
const r2 = [m, m].map((x) => x + 1);
nums = r2;
r2.push(9);
console.log(nums.join(), nums === r2);
nums = [[m]].map((a) => a[0] + 1);
console.log(nums.join(), [[m, 2]].map((a) => a[0] + a[1]).join());
