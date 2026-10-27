// One function array held by bindings of two element types where either
// binding admits `undefined`: an `any` function stored through one view
// answers what it returns when called through the other.
type F = (x: number) => number;
type G = (x: number) => unknown;
const tag: any = (x: any) => "t" + x;

const a: F[] | undefined = [(x) => x + 1];
const b: G[] | undefined = a;
b!.push(tag);
console.log(a![1](2), b![0](2), a!.length);

const c: F[] = [(x) => x * 2];
let d: G[] | undefined;
d = c;
d![0] = tag;
console.log(c[0](3));

const e: F[] | undefined = [tag];
console.log(e![0](4));

const k: F[] = [(x) => x - 1];
function mk(): G[] | undefined {
  return k;
}
mk()!.push(tag);
console.log(k[0](6), k[1](6));
