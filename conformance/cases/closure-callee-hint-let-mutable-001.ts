// A let the program rebinds is not typed by its first initializer.
function pick() { return (n: number, f: (x: number) => number) => f(n); }
function pick2() { return (n: number, f: (s: string) => string) => f("v" + n).length; }
function user() {
  let op = pick();
  op = pick2() as any;
  return op(1, (x) => x + 1);
}
console.log(user());
