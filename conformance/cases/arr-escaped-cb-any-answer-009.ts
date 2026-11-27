// Array.from and sort / toSorted hand their callback the elements of an
// array whose alias escaped as they are
const q1: any = [1, 2];
let a1: number[][] = [];
a1 = q1 as number[][];
console.log(JSON.stringify(Array.from(a1, (v: number[]) => typeof v)));

const q2: any = ["5", 7];
let a2: number[] = [];
a2 = q2 as number[];
const incs: ((v: number) => number)[] = [(v: number) => v + 1];
const r2 = Array.from(a2, incs[0]);
console.log(JSON.stringify(r2), typeof r2[0]);

const q3: any = [10, 9, 100];
let a3: string[] = [];
a3 = q3 as string[];
const cmps: ((a: string, b: string) => number)[] = [(a: string, b: string) => (a < b ? -1 : 1)];
const o = { cmp: (a: string, b: string): number => (a < b ? -1 : 1) };
console.log(JSON.stringify(a3.toSorted(o.cmp)));
a3.sort(cmps[0]);
console.log(JSON.stringify(a3));
