// forEach over objects whose callback overwrites the current slot, then reads its element parameter
class Cell { constructor(public name: string, public n: number) {} }
const arr: Cell[] = [];
for (let i = 0; i < 5; i++) { arr[i] = new Cell("v" + i, i); }
const junk: Cell[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk[junk.length] = new Cell("x" + i, 100 + i); }
function step(c: Cell, i: number): void {
  arr[i] = new Cell("w" + i, -i);
  churn();
  seen = seen + c.name + "|" + c.n + ",";
}
function run(xs: Cell[]): void { xs.forEach(step); }
run(arr);
console.log(seen, arr.length, arr[2].name);
