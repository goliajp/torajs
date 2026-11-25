// A local class instance shadowing a module array: its `forEach`
// callback is typed from the class method.
class Bag {
  forEach(cb: (n: number, tag: string) => void): void {
    cb(1, "one");
    cb(2, "two");
  }
}
const xs: string[] = ["a", "b"];
const seen: string[] = [];
xs.forEach((s) => { seen.push(s.toUpperCase()); });

function f(): string {
  const xs = new Bag();
  const out: string[] = [];
  xs.forEach((n, tag) => { out.push(tag + (n + 1)); });
  return out.join(",");
}
console.log("local", seen.join(","), f());
