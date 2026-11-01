// §16.2.1.6.4 — a var of a module only import() reaches is bound to
// undefined before any module body runs: the module's head reads
// undefined; once its body has run, every var reads its value,
// whatever its annotation or initializer
export function early(): string {
  return [typeof a, String(a), typeof u, String(u)].join(" ");
}
export function peek(): string {
  return [
    early(),
    typeof b, String(b),
    typeof s, String(s),
    typeof f, typeof arr, String(arr), typeof o, String(o),
  ].join(" ");
}
console.log("m head", early());
export var a = 1;
export var u;
export var b: number = 2;
export var s: string = "s";
export var f = (n: number): number => n + b;
export var arr = [1, 2, 3];
export var o = { k: 7 };
u = a + b;
console.log("m tail", peek(), f(1), arr.length, o.k);
