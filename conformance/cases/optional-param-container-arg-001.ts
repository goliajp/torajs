// An optional parameter takes the arguments its type takes: an empty
// array literal and a Map of any payload included, next to the shapes
// it already took.
class K {
  constructor(public n: number) {}
}
class K2 extends K {
  m = 1;
}
function fa(x?: number[]): number {
  return x ? x.length : -1;
}
function fo(x?: { a: number }): number {
  return x ? x.a : -1;
}
function ff(x?: () => number): number {
  return x ? x() : -1;
}
function fk(x?: K): number {
  return x ? x.n : -1;
}
function fs(x?: string[]): number {
  return x ? x.length : -1;
}
function fm(x?: Map<string, number>): number {
  return x ? x.size : -1;
}
console.log(fa([1, 2]), fo({ a: 4 }), ff(() => 5), fk(new K(6)), fk(new K2(7)), fs(["a"]));
console.log(fa(), fo(), ff(), fk(), fs(), fm());
console.log(fa([]), fs([]), fm(new Map()), fm(new Map([["a", 1]])));
