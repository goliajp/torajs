// items stored into an array by [].push.call, Array.prototype.push.apply
// and a spread call argument keep their kind; a number into a
// (number | null)[] stays a number
const a = [1, 2];
[].push.call(a, "x" as any);
console.log(a[2], typeof a[2], a.length);
const b = [1, 2];
Array.prototype.push.apply(b, ["y"] as any);
console.log(b[2], typeof b[2], b.length);
const c = [1, 2];
const strs: any[] = ["z"];
Array.prototype.push.call(c, ...(["w"] as any[]));
console.log(c[2], typeof c[2], c.length);
function q(xs: (number | null)[]) { Array.prototype.push.call(xs, 1.5); }
const d: (number | null)[] = [null, 2]; q(d);
let s = 0; for (let i = 1; i < d.length; i++) s += d[i]!;
console.log(s);
