// an absent optional function handed to any-typed stores
type F = (x: number) => number;
function a1(x: number): number { return x + 10; }
function put(o: any, xs: any[], f?: F) {
  o.u = f;
  xs[0] = f;
  xs.push(f);
  console.log(o.u, xs[0], xs[1], typeof o.u);
}
put({}, [], undefined);
put({}, [], a1);
const ys: (F | undefined)[] = [];
let fu: F | undefined = undefined;
ys.push(fu);
ys[1] = fu;
console.log(ys.length, ys[0], ys[1]);
const fl: any[] = new Array(2);
fl.fill(fu);
console.log(fl[0]);
