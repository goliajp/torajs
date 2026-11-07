// a class constructed with an `any` argument for a class-typed
// parameter builds an instance of that class: its prototype, accessors
// and methods are the class's, read typed or through `any`
class N {
  name: string;
  constructor(n: string) { this.name = n; }
}
class C {
  #n: N;
  constructor(n: N) { this.#n = n; }
  get name(): string { return this.#n.name; }
  greet(): string { return "hi " + this.#n.name; }
}
class D {
  n: N;
  constructor(n: N) { this.n = n; }
  get name(): string { return this.n.name; }
}
function show(tag: string, v: any): void {
  console.log(tag, Object.getPrototypeOf(v).constructor.name, v.name, "name" in v);
}
const arr: any[] = [new N("q")];
const x: any = arr[0];
show("private", new C(x));
show("public", new D(x));
const c = new C(x);
console.log(c instanceof C, c.name, c.greet());
const viaAny: any = c;
console.log(viaAny.greet(), viaAny.constructor === C);
function make(n: N): void {
  show("in fn", new D(n));
}
make(new N("p"));
make(arr[0]);
async function amake(n: N): Promise<void> {
  show("async", new C(n));
}
amake(arr[0]);
