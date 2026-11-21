// A read straight off a builtin's fresh array, never bound to a name,
// must see the element width the array was filled at. Each read goes to
// a parameter of its own so nothing else widens it.
const o = { a: 1.5, b: 2.25 };
function first(x: number) {
  console.log(x);
}
function sliced(x: number) {
  console.log(x * 3);
}
function last(x: number) {
  console.log(x + 0.5);
}
first(Object.values(o)[0]);
sliced(Object.values(o).slice(1)[0]);
last(Object.values(o).at(-1)!);

function str(x: string) {
  console.log(x, x.length);
}
const names = { alpha: 1, be: 2 };
str(Object.keys(names)[1]);
str(Object.getOwnPropertyNames(names)[0]);

function cell(x: number) {
  console.log(x * 2);
}
class Row {
  csv: string;
  constructor(csv: string) {
    this.csv = csv;
  }
  cells(): void {
    str(this.csv.split(",")[1]);
    cell(parseFloat(this.csv.split(",")[0]));
  }
}
new Row("0.25,x").cells();
