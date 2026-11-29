// A function value passed before a spread argument.
type F = (n: number) => number | string;
function ten(n: number): number {
  return n * 10;
}
class P {
  constructor(f: F, a: number) {
    const r = f(4);
    console.log(arguments.length, typeof r, r, a);
  }
}
new P((n: number) => n / 8, ...[1]);
new P(ten, ...[2]);
