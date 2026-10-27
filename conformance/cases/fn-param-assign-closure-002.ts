// A function-typed parameter the body assigns an arrow to, handed a
// top-level function by name at another call site.
function topFn(): number {
  return 7;
}
function topS(): string {
  return "t";
}
function fb(d?: () => number): number {
  if (d === undefined) d = () => 2;
  let g: () => number = d as () => number;
  return g();
}
console.log(fb(topFn), fb());
class M {
  run(d?: () => string): string {
    if (d === undefined) d = () => "m";
    return d();
  }
}
console.log(new M().run(topS), new M().run());
