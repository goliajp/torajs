// an `any` value unshifted, spliced or filled into an array of objects:
// the elements keep the value as given
class P {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
}
const v: any = { a: "s" };
const a = [{ a: 1 }, { a: 2 }];
a.unshift(v);
console.log(a.length, typeof a[0].a, a[0].a, a[1].a + a[2].a);
const b = [{ a: 1 }, { a: 2 }, { a: 3 }];
const out = b.splice(1, 1, v, 4 as any);
console.log(b.length, out[0].a, b[1].a, typeof b[2], JSON.stringify(b));
const c = [{ a: 1 }, { a: 2 }];
c.fill(v);
console.log(c[0].a, c[1].a, c[0] === c[1], typeof c[1].a);
const ps = [new P(1), new P(2)];
ps.unshift(null as any);
ps.fill({ x: "q" } as any, 2);
console.log(ps[0] === null, ps[1].x, ps[2].x, ps[2] instanceof P);
