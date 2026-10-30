type F = (n: number) => number;
function g(n: number): number { return n * 2; }
function pick(k: number): F | undefined { return k > 0 ? g : undefined; }
function pickn(k: number): F | null { return k > 0 ? g : null; }
function show(x: any): string { return String(x === undefined) + typeof x; }
for (const k of [0, 1]) {
  const y = pick(k);
  const n = pickn(k);
  const a: any = y;
  const b: any = n;
  console.log(a === undefined, typeof a, b === null, typeof b, show(y), show(n));
  console.log([y].length, [y][0] === undefined, [n][0] === null);
}
