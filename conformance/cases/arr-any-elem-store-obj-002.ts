// An `any` value stored into an element of an array the program
// annotated with a class or an object type, by an element store,
// splice or fill, is cast into the element type the annotation names,
// as push casts it: an instance of the class crosses as it is, an
// object that is no class instance with the fields' types is copied,
// and anything else throws a TypeError at the store. bun runs these
// stores (an annotation does nothing at run time), so this case is
// checked against its .expected: the throw is a deliberate departure,
// an annotated slot holds what its annotation says. Before, the element
// read the value's bits through the layout (garbage or a crash), and
// splice / fill were refused at compile time.
class C {
  a: number;
  constructor(a: number) {
    this.a = a;
  }
  twice() {
    return this.a * 2;
  }
}
class D extends C {}
function pick(k: number): any {
  if (k === 0) return new C(3);
  if (k === 1) return new D(4);
  if (k === 2) return JSON.parse('{"a":5}');
  if (k === 3) return { a: "x" };
  if (k === 4) return 9;
  return null;
}
function attempt(tag: string, f: () => void): void {
  try {
    f();
  } catch (e) {
    console.log(tag, e instanceof TypeError, (e as Error).message);
  }
}
for (let k = 0; k < 6; k++) {
  const v = pick(k);
  attempt("index " + k, () => {
    const xs: C[] = [new C(1), new C(2)];
    xs[0] = v;
    console.log("index", k, xs[0].a, xs[0] instanceof C, xs[0].twice(), xs[1].a);
  });
  attempt("splice " + k, () => {
    const xs: C[] = [new C(1), new C(2)];
    const out = xs.splice(1, 1, v);
    console.log("splice", k, xs[1].a, xs[1] instanceof D, out[0].a, xs.length);
  });
  attempt("fill " + k, () => {
    const xs: Array<C> = [new C(1), new C(2)];
    xs.fill(v, 1);
    console.log("fill", k, xs[0].a, xs[1].a, xs[1].twice());
  });
  attempt("object type " + k, () => {
    const ys: { a: number }[] = [{ a: 1 }];
    ys[0] = v;
    console.log("object type", k, typeof ys[0].a, ys[0].a);
  });
}
