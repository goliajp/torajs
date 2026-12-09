class A { add(n: number): number { return n + 1; } }
function __dispatch_add(a: A, n: number): number { return n * 100; }
console.log(__dispatch_add(new A(), 3));
