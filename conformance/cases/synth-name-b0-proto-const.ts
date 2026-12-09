class A { m(): string { return "A"; } }
const __proto_A = "user";
console.log(__proto_A, typeof A.prototype, new A().m());
