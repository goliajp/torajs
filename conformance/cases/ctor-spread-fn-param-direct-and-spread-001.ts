// One constructor reached both directly and through a spread, with
// arrows, a typed binding and a declared function.
type F = (n: number) => number | string;
class P {
  constructor(f: F) {
    const r = f(4);
    console.log(arguments.length, typeof r, r);
  }
}
const typed: F = (n: number): number | string => (n > 3 ? n * 10 : "lo");
function ten(n: number): number {
  return n * 10;
}
new P(typed);
new P((n: number) => n / 8);
new P(...[(n: number) => n * 10]);
new P(...[typed]);
new P(ten);
new P(...[ten]);
