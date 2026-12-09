class A { greet(): string { return "A"; } }
function __dispatch_greet(a: A): string { return "user"; }
const f = __dispatch_greet;
console.log(f(new A()));
console.log([new A()].map(__dispatch_greet).join(","));
