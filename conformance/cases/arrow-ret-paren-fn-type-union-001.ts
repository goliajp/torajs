// an arrow's return annotation may be a parenthesized function type in a union
const f = () => 3;
const g = (): (() => number) | null => f;
const h = g();
console.log(h === null ? "null" : h());
const k = (b: boolean): (() => number) | null => (b ? f : null);
console.log(k(false), k(true)!());
const s = (t: string): ((x: string) => string) | undefined =>
  t.length > 0 ? (x) => x + t : undefined;
const sf = s("!");
console.log(sf === undefined ? "none" : sf("hi"), s("") === undefined);
