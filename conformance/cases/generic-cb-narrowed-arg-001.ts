// A type parameter fixed by a variable whose declared type is wider than
// its type at the call: the callback parameter takes the narrowed type.
function eachTwice<T>(v: T, f: (x: T, i: number) => void): void {
  f(v, 0);
  f(v, 1);
}
function pick(n: number): string | undefined {
  return n > 0 ? "abc" : undefined;
}
let s: string | undefined = pick(Number(process.argv.length));
if (s !== undefined) {
  eachTwice(s, (x, i) => console.log(x.length + i, x.toUpperCase()));
}
let t: string | number = "q";
t = 4;
eachTwice(t, (x, i) => console.log(typeof x, x + i));
function inner(): void {
  const s: number = 7;
  eachTwice(s, (x, i) => console.log(x * 2 + i));
}
inner();
