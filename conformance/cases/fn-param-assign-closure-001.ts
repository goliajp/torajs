// A function-typed parameter the body itself assigns an arrow to,
// with no call site ever passing one: the parameter holds the closure.
function fb(d?: () => number): number {
  if (d === undefined) d = () => 2;
  let g: () => number = d as () => number;
  return g();
}
console.log(fb());
function fc(k: number, d?: (x: number) => number): number {
  if (d === undefined) {
    d = (x: number) => x + k;
  }
  return d(10);
}
console.log(fc(5));
class M {
  run(d?: () => string): string {
    if (d === undefined) d = () => "m";
    return d();
  }
}
console.log(new M().run());
