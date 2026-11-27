// The thrown array itself is the catch parameter inside a function
// body, a generator body and an async body too.

function same(a: any, b: any): boolean {
  return a === b;
}

function run(): void {
  const nums = [1, 2];
  let keep: number[] = [];
  try { throw nums; } catch (e: number[]) {
    keep = e;
    console.log("number[]", same(e, nums));
    e.push(3);
  }
  nums[0] = 9;
  console.log(nums.length, keep.length, keep[0], same(keep, nums));

  const strs = ["a"];
  try { throw strs; } catch (e: string[]) {
    e.push("b");
    console.log("string[]", same(e, strs), strs.length, strs[1]);
  }

  const objs = [{ v: 1 }];
  try { throw objs; } catch (e: { v: number }[]) {
    e[0].v = 2;
    console.log("{v:number}[]", same(e, objs), objs[0].v);
  }
}
run();

function* gen(xs: number[]) {
  try { throw xs; } catch (e: number[]) {
    yield same(e, xs);
    e.push(3);
    yield e.length;
  }
}
const g = [1, 2];
for (const v of gen(g)) console.log("gen", v);
console.log("gen after", g.length);

async function later(xs: number[]): Promise<void> {
  try { throw xs; } catch (e: number[]) {
    await null;
    console.log("async", same(e, xs), e[0] + e[1]);
    e[0] = 10;
  }
}
const a = [5, 6];
later(a).then(() => console.log("async after", a[0]));

function loop(): number {
  let total = 0;
  for (let i = 0; i < 5000; i++) {
    const xs = [i, i + 1];
    try { throw xs; } catch (e: number[]) {
      e.push(1);
      total += e.length + e[0];
    }
  }
  return total;
}
console.log("loop", loop());
