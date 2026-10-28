// `x as number` on a `number | undefined` is an assertion, not a
// ToNumber: an `undefined` it holds is still `undefined` afterwards.
function r(dx?: number): void {
  const x: number = dx as number;
  console.log(x, typeof x, x === undefined, x * 2, x + 0.5);
}
r();
r(undefined);
r(0);
r(-0.75);
r(NaN);
function r2(dx: number | undefined): void {
  var x: number = dx as number;
  console.log(x, typeof x);
}
r2(undefined);
r2(2.5);
