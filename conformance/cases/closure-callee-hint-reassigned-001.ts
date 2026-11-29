// A function declaration the program reassigns holds whatever it was
// last given, so a call through it is not typed by its declaration.
function op(n: number, a: (s: string) => string): string { return a("v" + n); }
function other(n: any, f: any): any { return f(n); }
function swap() {
  // @ts-ignore
  op = other;
}
swap();
console.log(op(1, (x) => x + 1));
