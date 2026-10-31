// An any-widened body's closures keep the types they read from anything
// but the widened parameter: a literal receiver, or a non-generic typed
// callee that declares the callback's parameter. What they read from the
// widened parameter binds as passed, nested closures included, and a
// written annotation stays as written.
function apply(cb: (n: number) => number, v: number): number { return cb(v); }
function viaApply(xs: number[]) { return apply(x => x + 1, xs[0]); }
function literalMap(xs: number[]) { return [1, 2].map(x => x * 2).join(",") + ":" + xs[0]; }
function applyConst(xs: number[]) { return apply(x => x * 3, 5) + ":" + xs[0]; }
function writtenParam(xs: number[]) { return xs.map((x: number) => typeof x).join(","); }
function writtenAcc(xs: number[]) {
  return xs.reduce((s: number, x) => s + (typeof x === "string" ? 10 : 1), 0);
}
function writtenRet(xs: number[]) { return xs.map((x): number => x * 2).join(","); }
function nested(xs: number[]) { return xs.map((x) => [1].map((y) => x + y)[0]).join(","); }
function nestedLiteral(xs: number[]) {
  return xs.map((x) => [1, 2].map((y) => y * 10).join("+") + x).join(",");
}
const nums: any[] = [3, 1, 2];
const mixed: any[] = ["a", 1];
const typed: number[] = [3, 1, 2];
console.log(viaApply(nums), viaApply(typed));
console.log(literalMap(nums), literalMap(mixed), literalMap(typed));
console.log(applyConst(nums), applyConst(mixed), applyConst(typed));
console.log(writtenParam(nums), writtenParam(mixed), writtenParam(typed));
console.log(writtenAcc(nums), writtenAcc(mixed), writtenAcc(typed));
console.log(writtenRet(nums), writtenRet(mixed), writtenRet(typed));
console.log(nested(nums), nested(mixed), nested(typed));
console.log(nestedLiteral(nums), nestedLiteral(mixed), nestedLiteral(typed));
