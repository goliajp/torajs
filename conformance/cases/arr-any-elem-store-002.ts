// an `any` value stored into an annotated `number[]`, `string[]` or
// `boolean[]` binding keeps its kind: reads see the value as given
const anyv: any = "3";
const arr: number[] = [1];
arr[0] = anyv;
console.log(typeof arr[0], arr[0] + 1, arr.length);
const strs: string[] = ["a", "b"];
const n: any = 4;
strs[1] = n;
strs.push(null as any);
console.log(typeof strs[1], strs[1] + 1, strs[2], strs.length);
let flags: boolean[] = [true];
flags.push(0 as any);
console.log(flags[1], typeof flags[1], flags.length);
function g(v: any): string {
  const ns: number[] = [10, 20];
  ns[1] += v;
  return String(ns[1]) + ":" + typeof ns[1];
}
console.log(g(1), g("x"), g(null));
