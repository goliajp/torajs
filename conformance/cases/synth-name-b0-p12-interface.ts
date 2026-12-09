interface G { greet(): string; }
class A implements G { greet(): string { return "A"; } }
class B implements G { greet(): string { return "B"; } }
function __dispatch_greet(g: G): string { return "user"; }
const gs: G[] = [new A(), new B()];
console.log(gs.map((g) => __dispatch_greet(g)).join(","));
