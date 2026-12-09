const __vtable_A = "user";
const __vtable_B = "user";
class A { m(): string { return "A"; } }
class B extends A { m(): string { return "B"; } }
const xs: A[] = [new A(), new B()];
console.log(__vtable_B, xs.map((x) => x.m()).join(","));
