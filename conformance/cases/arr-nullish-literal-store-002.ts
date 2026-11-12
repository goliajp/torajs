// An array literal of `null` / `undefined` alone handed values of one
// scalar kind keeps a typed lane that admits the nullish values beside
// them; values of mixed kinds, or of no scalar kind, make it `any[]`.
const n = [null, null];
n[0] = 1;
n.push(2.5);
let sum = 0;
for (const x of n) sum += x ?? 100;
console.log(n.length, n[0], n[1], n[2], sum, n.join(","));

let s = [undefined];
s[0] = "a";
s.push("b");
console.log(s.join("-"), typeof s[0], s.indexOf("b"), s.length);

const b = [null];
b.push(true);
b[0] = false;
console.log(b[0], b[1], b.length);

const anyv: any = JSON.parse('{"k":1}');
const p = [null];
p.push(anyv);
console.log(p[1].k, p.length, p[0]);
const q = [undefined];
const seven: any = "7";
q.push(seven);
console.log(q[1], typeof q[1]);

const g = [null, null];
g[0] = 1;
g.push("two");
console.log(g.length, g[0], g[1], g[2]);

const h = [undefined];
h.push(3, true);
console.log(h.length, h[1], h[2]);

let fs = [undefined, undefined];
Array.prototype.push.call(fs, function () {
  return 5;
});
[fs[0]] = [
  function () {
    return 6;
  },
];
for (fs[1] of [
  function () {
    return 7;
  },
]) {
}
let fx = [null];
fx[0] ??= function () {
  return 8;
};
console.log(fs.length, fs[0](), fs[1](), fs[2](), fx[0]());
