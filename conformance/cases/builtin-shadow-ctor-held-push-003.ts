// A constructor held in a function's const makes every builtin method
// call in the program dispatch at run time, whether the function only
// reads its name or patches its prototype: typed pushes give the same
// answers before the patch and reach it after.
function describe(v: any): string {
  const ctor = v.constructor;
  if (ctor !== undefined && ctor !== null && typeof ctor.name === "string") return ctor.name;
  return "?";
}
let calls = 0;
function patch(v: any): void {
  const ctor = v.constructor;
  const orig = ctor.prototype.push;
  ctor.prototype.push = function (this: any, ...items: any[]) {
    calls++;
    return orig.apply(this, items);
  };
}
function fill(q: string): string[] {
  const n: string[] = [];
  const s: string[] = q.split("&");
  for (let k = 0; k < s.length; k++) n.push(s[k]);
  return n;
}
console.log(describe([]), describe(new Map()), describe(JSON.parse("{}")));
console.log(fill("a&b").join(","), calls);
patch([]);
const xs: number[] = [];
for (let i = 0; i < 3; i++) xs.push(i);
console.log(fill("x&y&z").join(","), xs.join(","), calls);
