// an array binding that holds an `any` value appended to arrays whose
// element type takes it
const c: string[] = JSON.parse('["ab","cd"]');

const outer: string[][] = [];
outer.push(c);
outer.push(c, c);
outer.unshift(c);
outer.splice(0, 0, c);
outer.fill(c);
console.log(outer.length, outer[0] === c, outer.toSpliced(0, 0, c).length);

const anys: any[][] = [];
anys.push(c);
anys.unshift(c, c);
console.log(anys.length, anys[1][1]);

const maybe: (string[] | null)[] = [null];
maybe.push(c);
maybe.push(c, null);
console.log(maybe.length, maybe[1] === c);

const mixed: (string | number)[][] = [];
mixed.push(c);
mixed.push(c, [1]);
console.log(mixed.length, mixed[0][0]);

type F = (x: number) => number;
type G = (x: number, y: number) => number;
const t0: any = [(x: number) => x + 1, (x: number) => x * 2];
const fs: F[] = t0;
const gs: G[] = [];
gs.push(fs[0]);
gs.push(fs[0], fs[1]);
console.log(gs.length, gs[0](3, 4), gs[2](5, 0));

const t1: any = new Map([["k", 1]]);
const mm: Map<string, number> = t1;
const maps: Map<string, number>[] = [];
maps.push(mm);
maps.push(mm, mm);
console.log(maps.length, maps[0].get("k"));

function g(): void {
  const e: string[] = JSON.parse('["ef","gh"]');
  const local: string[][] = [];
  local.push(e);
  local.push(e, e);
  console.log(local.length, local[2][1]);
}
g();
