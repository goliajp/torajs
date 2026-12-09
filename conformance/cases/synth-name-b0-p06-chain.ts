class C { v = 0; add(n: number): C { this.v += n; return this; } }
function __dispatch_add(c: C, n: number): string { return "u" + n; }
console.log(__dispatch_add(new C(), 2), new C().add(1).add(2).v);
