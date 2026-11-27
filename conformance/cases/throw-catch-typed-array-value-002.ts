// The number-array reads of a caught `number[]` inside a function
// body.

function sum(x: number[]): number {
  let s = 0;
  for (const v of x) s += v;
  return s;
}

function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) {
    console.log(e[0] + 1, e[1] * 2);
    const n: number = e[1];
    console.log(n, typeof n);
    let s = 0;
    for (const x of e) s += x;
    console.log(s);
    console.log(e.reduce((a, b) => a + b, 0));
    const m: number[] = e.map((x) => x * 2);
    console.log(m.join(","), m.length);
    console.log(sum(e));
    console.log([...e].join(","));
    e.sort((a, b) => a - b);
    console.log(e.join(","), xs.join(","));
  }
}
run([3, 1.5, -2, 0.25]);
run([7, 8, 9]);

function halves(): void {
  const ys: number[] = [2, 4, 7];
  const h = ys.map((x) => x * 0.5);
  try { throw h; } catch (e: number[]) {
    console.log(e === h, e.join(","), sum(e));
  }
}
halves();
