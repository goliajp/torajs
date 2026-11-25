// A local array shadowing a module binding of a class type: its `map`
// callback is typed from the local.
class Bag {
  map(cb: (s: string) => void): void {
    cb("x");
  }
}
const xs = new Bag();
xs.map((s) => { console.log("user", s.toUpperCase()); });

function f(): string {
  const xs: number[] = [1, 2, 3];
  const r = xs.map((x) => typeof x + ":" + (x + 1));
  return r.join(",");
}
console.log("local", f());
