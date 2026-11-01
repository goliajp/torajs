// Objects of no class whose object type is unnamed, cast to a class
// type, and instances of other classes behind an interface that
// declares only a field, cast to a class type inside a method, read
// their own fields and run their own methods.
class N {
  x = 1;
  y = 10;
  sum(): number {
    return this.x + this.y + 100;
  }
}
function early(v: { y: number; x: number; sum(): number }): number {
  const n = v as N;
  n.x = n.x + 1;
  return n.sum() + n.y;
}
const o: { y: number; x: number; sum(): number } = {
  y: 7,
  x: 3,
  sum(): number {
    return this.x * 2;
  },
};
console.log("early", early(o), o.x);
const arr = [o] as N[];
console.log("arr", arr[0].x, arr[0].y, arr[0].sum());
const objs: { y: number; x: number; sum(): number }[] = [new N() as { y: number; x: number; sum(): number }, o];
for (const v of objs) {
  const w = v as N;
  console.log("each", w.x, w.y, w.sum());
}
function take(k: N): number {
  return k.sum() + k.x;
}
console.log("param", take(o as N), take(new N()));
const lit = { x: 5, y: 6, sum: (): number => 66 } as N;
console.log("lit", lit.x, lit.y, lit.sum());
class M {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
interface HasX {
  x: number;
}
class Box {
  items: HasX[] = [];
  total(): number {
    let t = 0;
    for (const i of this.items) t += (i as M).sum();
    return t;
  }
}
function fill<T extends HasX>(b: Box, mk: () => T): void {
  b.items.push(mk());
}
class P {
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
class Q {
  z = 3;
  x = 4;
  sum(): number {
    return this.x * 10;
  }
}
const b = new Box();
fill(b, () => new P());
fill(b, () => new M());
b.items.push(new Q());
console.log("total", b.total());
const pick = (k: number): HasX => (k > 0 ? new Q() : new P());
console.log("pick", (pick(1) as M).sum(), (pick(0) as M).sum(), (pick(1) as M).x);
