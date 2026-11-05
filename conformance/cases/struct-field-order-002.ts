// An object of an object type that names a class's fields in another
// order is admitted where the class is expected, and its fields are
// read and written by name there; an interface value likewise.
class N {
  x = 1;
  y = 10;
  sum(): number {
    return this.x + this.y + 100;
  }
}

function show(tag: string, n: N): void {
  console.log(tag, n.x, n.y, n.sum());
}

const o: { y: number; x: number; sum(): number } = {
  y: 4,
  x: 3,
  sum(): number {
    return -1;
  },
};
const n: N = o;
show("anon", n);
n.x = 30;
show("anon-write", n);
console.log("seen", o.x, o.y);

function anon(): { tag: string; y: number; x: number; sum(): number } {
  return { tag: "t", y: 5, x: 6, sum: () => 77 };
}
const k: N = anon();
k.y = k.y + 1;
show("anon-ret", k);

interface I {
  y: number;
  x: number;
  sum(): number;
}
const i: I = { y: 20, x: 21, sum: () => 99 };
const fromI: N = i;
fromI.y = 22;
show("iface", fromI);

const list: N[] = [new N(), o, i];
for (const e of list) show("mixed", e);
