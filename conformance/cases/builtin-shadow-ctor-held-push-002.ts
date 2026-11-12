// When the program really patches Array.prototype.push through a
// constructor it cannot name statically, typed arrays call the patch.
const w: any = [];
const c = w.constructor;
const orig = c.prototype.push;
let calls = 0;
c.prototype.push = function (this: any, ...items: any[]) {
  calls++;
  return orig.apply(this, items);
};
function fill(q: string): string[] {
  const n: string[] = [];
  const s: string[] = q.split("&");
  for (let k = 0; k < s.length; k++) n.push(s[k]);
  return n;
}
const xs: number[] = [];
xs.push(1);
xs.push(2.5);
console.log(fill("x&y&z").join(","), xs.join(","), calls);
