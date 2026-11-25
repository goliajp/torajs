// A class declaring `filter` and `map`: an array chain with unannotated
// callbacks takes the element type.
class Bag {
  filter(cb: (s: string) => void): Bag {
    cb("x");
    return this;
  }
  map(cb: (s: string) => void): Bag {
    cb("y");
    return this;
  }
}
const seen: string[] = [];
new Bag().filter((s) => { seen.push(s.toUpperCase()); }).map((s) => { seen.push(s + s.length); });

const xs: number[] = [1, 2, 3, 4, 5];
const r = xs
  .filter((x) => x % 2 === 1)
  .map((x) => x * 10)
  .filter((x) => x > 10)
  .map((x) => typeof x + ":" + x.toFixed(1));
console.log("chain", seen.join(","), r.join(","));
