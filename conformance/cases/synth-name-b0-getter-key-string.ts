class A { get x(): number { return 1; } set x(v: number) {} }
const a = new A();
const k: string = ["__getter", "x"].join("_");
console.log(a.x, (a as any)[k], k in (a as any), Object.getOwnPropertyNames(A.prototype).sort().join(","));
