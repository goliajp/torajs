class A { m(): string { return "A1"; } m$$anywv(): string { return "A2"; } }
class B extends A { m(): string { return "B1"; } m$$anywv(): string { return "B2"; } }
const xs: A[] = [new A(), new B()];
console.log(xs.map((x) => x.m()).join(","), xs.map((x) => x.m$$anywv()).join(","));
