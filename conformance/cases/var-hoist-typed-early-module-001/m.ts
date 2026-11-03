// a statically imported module reads its typed vars before their
// declarations, directly and through its functions, then writes them;
// `g` and `hide` are the module's own (nothing imports them)
export function px(): string { return typeof b + ":" + b + ":" + (b + 1); }
export function pf(): string { return typeof f + ":" + typeof arr + ":" + arr + ":" + hide(); }
function hide(): string { return typeof g + ":" + String(t); }
console.log("m head", typeof b, b, typeof arr, px(), pf());
export var b: number = 2;
export var f = (n: number): number => n + b;
export var arr = [1, 2, 3];
var g = (n: number): number => n * 2;
var t: string = "t";
b = b + 10;
arr.push(4);
console.log("m tail", px(), pf(), f(1), g(2));
