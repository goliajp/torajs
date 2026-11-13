// A hidden class colliding with an entry class of the same name is
// renamed; its fields declared without an initializer still hold
// undefined until something stores into them.
class B {
  n: number;
  s: string;
  constructor() {
    console.log("lib", this.n, this.s);
    this.n = 1;
    this.s = "set";
  }
}
export function mkB(): string {
  const b = new B();
  return b.n + ":" + b.s;
}
