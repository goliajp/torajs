// A generator yielding an empty array literal under an array yield
// type, with every binding at the top level.
function* nums(): Generator<number[]> {
  yield [];
  yield [1];
}
function* strs(): Generator<string[]> {
  yield [];
}
function* nested(): Generator<number[][]> {
  yield [[]];
}

const out: number[][] = [];
for (const xs of nums()) {
  xs.push(out.length + 10);
  out.push(xs);
}
console.log({ v: out });

const s = strs().next().value;
s.push("t");
console.log(s);

const n = nested().next().value;
n[0].push(2);
console.log({ v: n });
