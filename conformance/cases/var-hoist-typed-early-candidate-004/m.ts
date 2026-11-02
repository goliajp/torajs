// §16.2.1.6.4, §14.3.1.2 — a module only import() reaches: a typed
// `var` has no dead zone, so its own initializer reads it as undefined
export var o: { n: number } = { n: typeof o === "undefined" ? 1 : 2 };
export var s: string = typeof s + "!";
export var k: number = (typeof k === "undefined" ? 10 : 20) + 1;
export var a: number[] = [typeof a === "undefined" ? 3 : 4];
export function peek(): string { return o.n + " " + s + " " + k + " " + a[0]; }
console.log("m", peek());
