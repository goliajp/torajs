// an `any` value stored into an element of an array whose literal held
// only objects of one shape, or instances of one class: the element
// keeps the value as given
class C {
  a: number;
  constructor(a: number) {
    this.a = a;
  }
  twice() {
    return this.a * 2;
  }
}
const arr = [{ a: 1 }];
const v: any = { a: "x" };
arr[0] = v;
console.log(typeof arr[0].a, arr[0].a, arr.length);
const b = [{ a: 1, b: 2 }, { a: 3, b: 4 }];
b[1] = 5 as any;
console.log(b[0].a + b[0].b, typeof b[1], String(b[1]), b[1].a);
const c = [{ n: "p" }];
c[0] = null as any;
c.push({ n: "q" });
console.log(c[0] === null, c[1].n, c.length);
function f(w: any) {
  const xs = [{ k: 1 }, { k: 2 }];
  xs[0] = w;
  return typeof xs[0] + ":" + JSON.stringify(xs);
}
console.log(f({ k: "s", z: true }), f(undefined), f([1, 2]));
const d = [{ a: 1 }];
const e = d;
e[0] = { a: [7, 8] } as any;
console.log(Array.isArray(d[0].a), JSON.stringify(d), d === e);
const typed = [{ a: 1 }, { a: 2 }];
typed[1] = { a: 40 };
console.log(typed[0].a + typed[1].a);
const cs = [new C(1), new C(2)];
cs[0] = new C(3) as any;
cs[1] = { a: "s" } as any;
console.log(cs[0].a, cs[0] instanceof C, cs[0].twice(), cs[1].a, cs[1] instanceof C);
