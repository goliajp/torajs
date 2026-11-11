// A constructor read off an `any` value and held in a binding makes
// every builtin method call in the program dispatch at run time.
// Typed arrays reached that way must still hold what was pushed.
function splitCopy(q: string): string[] {
  const n: string[] = [];
  const s: string[] = q.split("&");
  for (let k = 0; k < s.length; k++) n.push(s[k]);
  return n;
}
function plainCopy(xs: string[]): string[] {
  const n: string[] = [];
  for (let k = 0; k < xs.length; k++) n.push(xs[k] + "!");
  return n;
}
function nums(k: number): number[] {
  const n: number[] = [];
  for (let i = 0; i < k; i++) n.push(i * 1.5);
  return n;
}
function viaUnshift(q: string): string[] {
  const n: string[] = [];
  const s: string[] = q.split(",");
  for (let k = 0; k < s.length; k++) n.unshift(s[k]);
  return n;
}
const w: any = JSON.parse("1");
const c = w.constructor;
const a = splitCopy("x&yy&zzz");
console.log(a.join(","), a.length, a[2].length);
console.log(splitCopy("ab&cd").indexOf("cd"));
console.log(plainCopy(["p", "q"]).join(","));
console.log(nums(4).join(","));
console.log(viaUnshift("1,22,333").join("|"));
const many: string[] = [];
for (let r = 0; r < 50; r++) {
  const parts: string[] = ("r" + r + ":a:b").split(":");
  many.push(parts[0]);
}
console.log(many[0], many[49], many.length);
console.log(typeof c, c === Number);
