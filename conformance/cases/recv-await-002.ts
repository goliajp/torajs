// Awaited bindings chain: the second await reads its receiver's type
// from the first one, through a method and a function that settle
// `Promise.resolve(new C())`.

class Leaf {
  vals: number[] = [1, 2, 3];
  sum(cb: (n: number) => number): number {
    let s = 0;
    for (const v of this.vals) s += cb(v);
    return s;
  }
}
class Tree {
  leaf(): Promise<Leaf> { return Promise.resolve(new Leaf()); }
}
function open(): Promise<Tree> { return Promise.resolve(new Tree()); }
async function main(): Promise<void> {
  const t = await open();
  const l = await t.leaf();
  console.log(l.sum((n) => n + 0.5));
}
main();
