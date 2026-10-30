// a bare top-level function stored into any-element slots
type F = (x: number) => number;
function a1(x: number): number { return x + 10; }
const ys: (F | undefined)[] = [];
ys.push(a1);
ys[1] = a1;
console.log(ys.length, ys[0]?.(1), ys[1]?.(2));
const fl: any[] = new Array(2);
fl.fill(a1);
console.log(typeof fl[0], fl[1](3));
const o: any = {};
o.k = a1;
console.log(typeof o.k, o.k(4));
