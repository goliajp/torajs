// an array binding widened to admit null / undefined beside its
// element kind reads, adds, iterates, pushes and sorts those elements
// as the values they are
let f = [1.5, 2];
f = [null, 2.5, undefined];
console.log(f[0] + 1, f[2] + 1, f[1] + 1);

let u = [1, 2];
u = [undefined, 3, null];
console.log(u[0] + 1, u[2] + 1, u[1] * 2);

let s = ["a", "b"];
s = ["c", undefined, null];
console.log(s[2] + "x", s[1] + "x", s[0] + "x");
for (const v of s) console.log(v === null, v === undefined, typeof v);
for (const v of u) console.log(v);

s.push("d");
u.push(7);
console.log(s.length, u.length, s.join("|"), u.join("|"));

let t = ["b", "a"];
t = ["c", null, undefined, "a", "nulm", "num"];
t.sort();
console.log(t.length, t.join(","), t[t.length - 1] === undefined);

let n = [3, 1];
n = [null, 2, undefined, 10, 1];
n.sort();
console.log(n.join(","), n[4]);

let b = [true];
b = [false, null, true];
console.log(b[1] === null, b.length, String(b[1]), b[0] || "no");
