// A function that returns an element of a module-level `any[]` hands
// its caller a reference of the caller's own: releasing the result
// leaves the element alive in the array (ECMA-262 §27.7.5.3 reads the
// same promise again on the second await).

function frac(n: number): Promise<number> {
  return new Promise((r) => r(n / 2));
}
const box: any[] = [frac(9), { a: 1 }, frac(7)];

function first(): Promise<number> {
  return box[0];
}
function obj(): any {
  return box[1];
}
const third: () => Promise<number> = () => box[2];

function churn(): number {
  let c = 0;
  for (let i = 0; i < 5; i++) {
    const p = first();
    const o = obj();
    const q = third();
    if (p !== undefined && o.a === 1 && q !== undefined) c++;
  }
  return c;
}

async function main() {
  console.log("churn", churn());
  console.log("first", await first());
  console.log("again", await box[0]);
  console.log("obj", obj().a, box[1].a);
  console.log("third", await third(), await box[2]);
}
main();
