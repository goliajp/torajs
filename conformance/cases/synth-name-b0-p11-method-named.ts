class A { greet(): string { return "A"; } __dispatch_greet(o: A): string { return "m"; } }
const a = new A();
console.log(a.__dispatch_greet(a));
