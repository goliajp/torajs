// function-or-undefined joins through nested choices and slots
type F = (x: number) => number;
function a1(x: number): number { return x + 10; }
function a2(x: number): number { return x * 10; }
const yes = Math.random() < 2;
const n: F | undefined = yes ? (yes ? a1 : undefined) : a2;
console.log(n?.(1));
const m = yes ? undefined : yes ? a1 : undefined;
console.log(m, m?.(2));
class Box { f: F | undefined = undefined; }
const bx = new Box();
bx.f = yes ? a2 : undefined;
console.log(bx.f?.(3));
const list: (F | undefined)[] = [];
list.push(yes ? a1 : undefined, yes ? undefined : a2);
console.log(list.length, list[0]?.(4), list[1]);
let acc = 0;
for (let i = 0; i < 6; i++) {
  const g: F | undefined = i % 3 === 0 ? undefined : i % 3 === 1 ? a1 : a2;
  acc += g ? g(i) : -1;
}
console.log(acc);
