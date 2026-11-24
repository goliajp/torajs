// findLast over objects whose predicate overwrites the slot it then reports as found
class Cell { constructor(public name: string, public n: number) {} }
const arr: Cell[] = [];
for (let i = 0; i < 5; i++) { arr[i] = new Cell("v" + i, i); }
const junk: Cell[] = [];
function churn(): void { for (let i = 0; i < 8; i++) junk.push(new Cell("x" + i, 100 + i)); }
const r = arr.findLast((c, i) => {
  arr[i] = new Cell("w" + i, -i);
  churn();
  return c.n === 3;
});
churn();
console.log(r === undefined ? "u" : r.name + "|" + r.n, arr[3].name, junk.length);
