// §14.3.2 / §16.1.7 — a `var` is bound to undefined before the script
// runs, whatever its annotation or initializer: a read written ahead
// of the declaration reads undefined, never a dead-zone error
console.log(typeof x, x, typeof s, s, typeof b, b);
console.log(typeof f, typeof arr, typeof o, f, arr, o);
console.log("" + arr, x + 1, s + "!", String(o), [x, s, b].join("|"));
var x: number = 1;
var s: string = "s";
var b: boolean = true;
var f = (n: number): number => n + 1;
var arr = [1, 2, 3];
var o = { k: 7 };
console.log(typeof x, x, typeof s, s, typeof b, b, typeof f, f(1));
console.log("" + arr, x + 1, arr.length, o.k);
