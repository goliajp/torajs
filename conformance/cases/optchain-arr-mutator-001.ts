// `xs?.pop()` / `xs?.shift()` / `xs?.unshift(v)` on a present array
// are the ordinary mutator calls on that array.
const xs = [10, 20, 30];
xs?.pop();
console.log(xs.length);

const anys: any[] = [1, "a", true];
const last = anys?.pop();
console.log(last, anys.length);

const ys = [1, 2, 3];
ys?.shift();
ys?.reverse();
console.log(ys.join(","));

const zs = [3, 1, 2];
zs?.reverse();
zs?.sort();
zs?.unshift(9);
console.log(zs.join(","), zs?.splice(0, 1).join(","), zs.join(","));
zs?.fill(0);
console.log(zs.join(","));

class Box {
  arr: number[] = [1, 2, 3];
}
const b = new Box();
console.log(b.arr?.pop(), b?.arr.pop(), b.arr.length);

const g = [1, 2, 3];
function takeFirst() {
  return g?.shift();
}
console.log(takeFirst(), g.length);

function id(v: number | undefined) {
  return v;
}
const ws = [1, 2, 3];
console.log(id(ws?.pop()), ws.length);

const ps: number[] = [1, 2];
console.log(ps?.push(7), ps.join(","), ps?.indexOf(7));

function mk(): number[] {
  return [1, 2, 3];
}
console.log(mk()?.pop(), mk()?.shift(), [1, 2]?.pop());
