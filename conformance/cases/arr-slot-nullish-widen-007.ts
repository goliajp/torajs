// a binding a widened array flows into holds the same array, so it
// widens with it, annotated or not
function sameFn() {
  let xs = [1, 2];
  const ys: number[] = xs;
  xs[0] = 7;
  xs = [null, 4];
  return ys[0] + ":" + ys.length + ":" + xs[0];
}
console.log(sameFn());

let gx = [1, 2];
let gy: number[] = gx;
gx[1] = 5;
console.log(gy[1]);
gx = [null, 3];
gy = gx;
console.log(gy[0], gy[1], gy.length, gy[0] === null);
gx[1] = 8;
console.log(gy[1]);

function anyWiden() {
  let xs = [1, 2];
  const ys: Array<number> = xs;
  xs[0] = 7;
  xs = ["a"];
  return ys[0] + ":" + xs[0];
}
console.log(anyWiden());

function chain() {
  let a = ["p", "q"];
  let b: string[] = a;
  const c: string[] = b;
  a = [undefined, "r"];
  b = a;
  return String(b[0]) + c[1] + (b === a);
}
console.log(chain());
