// A binding initialized by `xs.map(..)` takes the class method's return
// type only where `xs` is the class instance.
class Grid {
  cells: number[] = [1, 2, 3];
  map(f: (x: number) => number): number[] {
    return this.cells.map(f);
  }
}
function a(): string {
  const xs: string[] = ["p", "q"];
  const ys = xs.map((s) => s + s);
  const out: string[] = [];
  ys.forEach((y) => { out.push(y.toUpperCase()); });
  return out.join(",");
}
function b(): string {
  const xs: Grid = new Grid();
  const ys = xs.map((x) => x + 1);
  const out: string[] = [];
  ys.forEach((y) => { out.push(y.toFixed(1)); });
  return out.join(",");
}
console.log("scoped", a(), b());
