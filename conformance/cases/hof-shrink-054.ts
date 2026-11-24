// find over objects whose predicate shortens the source through a parameter alias and keeps reading
class Cell { constructor(public name: string, public n: number) {} }
const arr: Cell[] = [];
for (let i = 0; i < 5; i++) { arr[i] = new Cell("v" + i, i); }
const junk: Cell[] = [];
let seen = "";
function churn(): void { for (let i = 0; i < 8; i++) junk.push(new Cell("x" + i, 100 + i)); }
function shrink(): void { arr.length = 1; churn(); }
function step(c: Cell): boolean {
  if (c !== undefined && c.name === "v1") shrink();
  seen += (c === undefined ? "u" : c.name + "|" + c.n) + ",";
  return false;
}
function run(xs: Cell[]): Cell | undefined { return xs.find(step); }
const r = run(arr);
console.log(r === undefined, seen, arr.length);
