// an array held as `any` (what an any-returning call, or `map` off an
// any receiver, answers) decodes into a typed array binding, return
// value or assignment: its elements read as the values they hold
function anyArr(): any {
  return [0.5, 1.25];
}
function anyStrs(): any {
  return ["x", "y"];
}
const zs: number[] = anyArr();
console.log(zs[0], zs[1], zs[0] + zs[1]);
const src: any = [0.5, 2];
const m: number[] = src.map((x: any) => x * 3);
console.log(m[0], m[1], m.length);
function back(): number[] {
  return anyArr();
}
const r = back();
console.log(r[0] * 2, r.length);
let w: number[] = [9];
w = src.map((x: any) => x + 0.25);
console.log(w[0], w[1]);
const ss: string[] = anyStrs();
console.log(ss[0] + ss[1], ss.length);
let bs: boolean[] = [];
bs = ([true, false] as any).map((b: any) => !b);
console.log(bs[0], bs[1]);
