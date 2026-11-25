// A binding initialized by a builtin `map` does not take the return type
// of a class `map`.
class Grid {
  cells: number[] = [1, 2];
  map(f: (x: number) => number): number[] {
    return this.cells.map(f);
  }
}
const g = new Grid();
const strs: string[] = ["a", "bb", "ccc"];
const ys = strs.map((s) => s + "!");
const out: string[] = [];
ys.forEach((y) => { out.push(y.toUpperCase() + y.length); });
console.log("arr", out.join(","), g.map((x) => x * 3).join(","));
