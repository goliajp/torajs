class A { greet(): string { return "A.greet"; } }
function __dispatch_greet(a: A): string { return "user:" + a.greet(); }
console.log(__dispatch_greet(new A()));
