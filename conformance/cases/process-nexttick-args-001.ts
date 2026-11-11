// the arguments after the callback reach it, evaluated at the call;
// a named function and a recursive chain of ticks
function show(a: number, b: string, c: boolean): void {
  console.log("show", a, b, c);
}
let x = 1;
process.nextTick(show, x, "two", true);
x = 5;
process.nextTick((...rest: any[]) => console.log("rest", rest.length, rest.join("|")), 1, "a", null);
process.nextTick(() => console.log("no args"));

let n = 0;
function again(): void {
  n++;
  if (n < 5) process.nextTick(again);
  else console.log("chain done", n);
}
process.nextTick(again);
Promise.resolve().then(() => console.log("microtask sees", n));
console.log("sync", x, n);
