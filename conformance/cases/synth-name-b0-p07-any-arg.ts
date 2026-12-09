class A { greet(): string { return "A"; } }
function __dispatch_greet(a: any): string { return "user"; }
const v: any = new A();
console.log(__dispatch_greet(v), __dispatch_greet(1));
