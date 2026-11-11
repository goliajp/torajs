// A class accessor named `name` or `length` is read through the
// prototype once a write reached that prototype, like any other name:
// the prototype keeps the declared getter (an attribute-only redefine)
// or answers the replaced one. A class method `name` read off an
// instance is the method itself. A write of another key, or a
// redefine from a static block as File does, is such a write too.
class F {
  #name: string;
  constructor(n: string) {
    this.#name = n;
  }
  get name(): string {
    return this.#name;
  }
  get length(): number {
    return this.#name.length;
  }
}
for (const k of ["name", "length"]) {
  Object.defineProperty(F.prototype, k, { enumerable: true });
}
const f = new F("a.txt");
const a: any = f;
console.log(f.name, f.length, a.name, a.length, a["name"]);
console.log(Object.keys(F.prototype).join(","));
class G extends F {}
const g = new G("q");
console.log(g.name, g.length, (g as any).name);
class H {
  get name(): string {
    return "h";
  }
}
Object.defineProperty(H.prototype, "name", { get: () => "replaced" });
console.log(new H().name, (new H() as any).name);
class M {
  name(): number {
    return 1;
  }
}
const m: any = new M();
console.log(typeof m.name, m.name === M.prototype.name);
class P {
  #name: string;
  constructor(n: string) {
    this.#name = n;
  }
  get name(): string {
    return this.#name;
  }
  get length(): number {
    return this.#name.length;
  }
}
Object.defineProperty(P.prototype, "x", { enumerable: true, value: 1 });
const p = new P("pp");
console.log(p.name, p.length, (p as any).x, (p as any).name);
class B {
  #name: string;
  constructor(n: string) {
    this.#name = n;
  }
  get name(): string {
    return this.#name;
  }
  static {
    for (const k of ["name"]) {
      Object.defineProperty(B.prototype, k, { enumerable: true });
    }
  }
}
console.log(new B("b").name, Object.keys(B.prototype).join(","));
