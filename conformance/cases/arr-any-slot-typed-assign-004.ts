// arrays a built-in allocates for its result, of elements held as
// `any`, decode into a binding typed number[]: nothing else holds them
function mk(v: number) {
  let nums: number[] = [0];
  nums = [v, v].map((x) => x * 2);
  nums.push(1);
  console.log(nums.join(), nums.length);
  const a: number[] = [v, 1].map((x: any) => x);
  const b: number[] = ([v] as any[]).slice();
  const c: number[] = Array.from([v] as any[]);
  const d: number[] = Array.of(v as any, 5 as any);
  const e: number[] = ([v] as any[]).concat([6 as any]);
  a.push(0.5);
  console.log(a.join(), b.join(), c.join(), d.join(), e.join());
  console.log(a[2] + b[0] + c[0] + d[1] + e[1]);
}
mk(2);
mk(3);
