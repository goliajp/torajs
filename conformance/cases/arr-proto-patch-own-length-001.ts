// a module that can reach Array.prototype still reads an array's own
// `length` typed: appends through `out[out.length]` grow the array
function proto(): any {
  return Object.getPrototypeOf(Array.prototype);
}
function viaSplit(s: string): string[] {
  const out: string[] = [];
  for (const seg of s.split("/")) out[out.length] = seg;
  return out;
}
function viaIndex(xs: number[]): number[] {
  const out: number[] = [];
  for (let i = 0; i < xs.length; i++) out[out.length] = xs[i] * 2;
  return out;
}
const a = viaSplit("a/b/c");
console.log(a[0], a[1], a[2], a.length);
const b = viaIndex([1, 2]);
console.log(b.join(","), b.length);
const s = "héllo";
console.log(s.length, typeof proto);
