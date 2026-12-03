// An async function that runs off its end settles with undefined,
// whatever its declared return type.
class C {
  v = 1;
}
async function n(f: boolean): Promise<number> {
  if (f) return 1;
}
async function s(f: boolean): Promise<string> {
  if (f) return "x";
}
async function arr(f: boolean): Promise<number[]> {
  if (f) return [1];
}
async function obj(f: boolean): Promise<C> {
  if (f) return new C();
}
async function gen<T>(f: boolean, v: T): Promise<T> {
  if (f) return v;
}
async function main() {
  const off = process.argv.length > 100;
  const a = await n(off);
  console.log(a === undefined, typeof a);
  const b = await s(off);
  console.log(b === undefined, typeof b);
  const c = await arr(off);
  console.log(c === undefined, typeof c);
  const d = await obj(off);
  console.log(d === undefined, typeof d);
  const e = await gen<string>(off, "q");
  console.log(e === undefined, typeof e);
  const g = await gen<number[]>(off, [2]);
  console.log(g === undefined, typeof g);
}
main();
