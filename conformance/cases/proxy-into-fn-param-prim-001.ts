// A function parameter filled off a spread binds the argument as it
// is (§10.2.1.3 checks nothing at binding): a number, a boolean or a
// short string held in a function slot is released without a call,
// and only calling it raises the TypeError.
type F = (x: number) => number;
const held: F[] = [];
function keep(cb: F): void {
  held.push(cb);
}
function swap(cb: F): number {
  let g: F = cb;
  g = (x: number) => x;
  return g(2);
}
keep(...([42] as any[]));
keep(...([true] as any[]));
keep(...(["ab"] as any[]));
keep(...([1.5] as any[]));
console.log("held", held.length);
held.length = 0;
console.log("released", held.length);
console.log(swap(...([7] as any[])), swap(...(["s"] as any[])));
try {
  keep(...([3] as any[]));
  held[0](1);
} catch (e) {
  console.log("call threw", e instanceof TypeError);
}
