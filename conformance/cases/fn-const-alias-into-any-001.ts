type F = (n: number) => number;
function inc(n: number): number { return n + 1; }
function dbl(n: number): number { return n * 2; }
function id<T>(x: T): T { return x; }
function show(x: any): string { return typeof x; }
function run(): void {
  const u: F | undefined = inc;
  const r = id(u);
  console.log(r === undefined ? "none" : r(41));
  const w: F = dbl;
  console.log(id(w)(4), show(w), show(u));
  const a: any = w;
  console.log(a(5), a === id(w));
}
run();
const top: F = inc;
const boxed: any = top;
console.log(id(top)(1), boxed(2), show(top), boxed === id(top));
