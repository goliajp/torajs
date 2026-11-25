// every over objects whose predicate overwrites the current slot, then reads its own element
class Cell { constructor(public name: string, public n: number) {} }
const arr: Cell[] = [];
for (let i = 0; i < 5; i++) { arr[i] = new Cell("v" + i, i); }
const junk: Cell[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push(new Cell("x" + i, 100 + i)); }
const all = arr.every((c, i) => {
  arr[i] = new Cell("w" + i, -i);
  churn();
  seen += c.name + "|" + c.n + ",";
  return true;
});
console.log(all, seen, arr[2].name);
