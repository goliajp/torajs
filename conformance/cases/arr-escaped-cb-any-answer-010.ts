// an array lowered boxed only for its union element type hands the
// callback elements of the types it declares, and the mapped array
// stays one a typed binding reads
type Nd = { n: number };
function wide(x: Nd | null | undefined): number {
  return x === null ? -1 : x === undefined ? -2 : x.n;
}
function tot(xs: number[]): number {
  let s = 0;
  for (const x of xs) s += x;
  return s;
}
const q: any = [{ n: 1 }, 5];
let e: (Nd | undefined)[] = [];
e = q as (Nd | undefined)[];
console.log(JSON.stringify(e.map(wide)));
const v: Nd | undefined = { n: 3 };
const w: Nd | undefined = undefined;
const r: number[] = [v, w].map(wide);
const box = { xs: r };
console.log(tot(r), tot(box.xs), JSON.stringify(r.map((x) => x / 2)), r.indexOf(-2));

const qa: any = [[1], 5];
let ea: (number[] | null | undefined)[] = [];
ea = qa as (number[] | null | undefined)[];
const g = (x: number[] | null | undefined) => (x ? x.length : -1);
console.log(JSON.stringify(ea.map(g)));
const ns: (number[] | null | undefined)[] = [[1, 2], null, [3]];
const lens: number[] = ns.map(g);
console.log(tot(lens), JSON.stringify(lens.toSorted((a, b) => a - b)), Math.max(...lens));
