// §16.1.7 — a function called before a typed `var`'s declaration runs
// reads the binding undefined (not a zero, not null, not a crash);
// after the declaration it reads the value
function peek(): string {
  return [
    typeof x, String(x), typeof s, String(s), typeof b, String(b),
    typeof f, typeof arr, typeof o, String(arr), String(o),
  ].join(" ");
}
function cat(): string { return "" + arr + "|" + s; }
function inc(): number { return x + 1; }
function flip(): boolean { return !b; }
function deep(): string { return peek(); }
console.log(peek());
console.log(cat(), inc(), flip(), deep() === peek());
var x: number = 1;
var s: string = "s";
var b: boolean = true;
var f = (n: number): number => n + 1;
var arr = [1, 2, 3];
var o = { k: 7 };
console.log(peek());
console.log(cat(), inc(), flip(), f(2), arr.length, o.k);
