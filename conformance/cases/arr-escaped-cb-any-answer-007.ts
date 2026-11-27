// a callback read out of an element, a field, a conditional or a local
// bound to one of those may be handed any element of an array whose
// alias escaped; it binds the element as it is and answers in any kind
const q1: any = [1, 2];
let a1: number[][] = [];
a1 = q1 as number[][];
const lens: ((v: number[]) => number)[] = [(v: number[]) => v.length];
console.log(JSON.stringify(a1.map(lens[0])));

const q2: any = [1, 0];
let a2: number[][] = [];
a2 = q2 as number[][];
const pick = process.argv.length > 0;
console.log(JSON.stringify(a2.filter(pick ? (v: number[]) => v.length === undefined : (v: number[]) => false)));

const holder = { f: (v: number[]): number => v.length };
console.log(JSON.stringify(a1.map(holder.f)));

const q3: any = ["5", 7];
let a3: number[] = [];
a3 = q3 as number[];
const incs: ((v: number) => number)[] = [(v: number) => v + 1];
const r3 = a3.map(incs[0]);
console.log(JSON.stringify(r3), typeof r3[0]);
const inc = incs[0];
console.log(JSON.stringify(a3.map(inc)));

const q4: any = [1, 2];
let a4: string[] = [];
a4 = q4 as string[];
const ids: ((v: string) => string)[] = [(v: string) => v];
const r4: string[] = a4.map(ids[0]);
const alias = r4;
console.log(typeof alias[0], alias.length, JSON.stringify(alias));
const strs = { f: (v: string): string => v };
function kinds(xs: string[]): string {
  return JSON.stringify(xs.map((s) => typeof s));
}
console.log(kinds(a4.map(strs.f)));
