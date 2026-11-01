// §16.2.1.5.3 / §16.2.1.6.4 — a module only import() reaches binds its
// vars to undefined and runs their initializers when that import is
// evaluated, in source order with the rest of its body
export function peek(): string { return typeof a + " " + typeof u; }
export function bump(): number { a = a + 1; return a; }
console.log("m", peek());
export var a = (console.log("init a"), 1);
export var b: number = (console.log("init b"), 2);
export var f = (n: number): number => n + b;
export var arr = [1, 2, 3];
export var o = { k: 7 };
export var u;
a = a + 10;
arr.push(4);
console.log("m", a, b, peek(), f(1), arr.length, o.k, u);
