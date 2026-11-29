// A `let` head's destructured names are mutable bindings: the loop body
// may assign them, and each iteration gets its own copy.
const pairs: number[][] = [[1, 2], [3, 4]];
for (let [a, b] of pairs) {
  a = a + 100;
  b *= 2;
  console.log(a, b);
}

type P = { x: number; y: string };
const ps: P[] = [{ x: 1, y: "a" }, { x: 2, y: "b" }];
for (let { x, y } of ps) {
  x += 10;
  y = y + y;
  console.log(x, y);
}

type Q = { x: number; z?: number };
const qs: Q[] = [{ x: 1 }, { x: 2, z: 7 }];
for (let { x: px, z = 5 } of qs) {
  px = px * 3;
  z = z - 1;
  console.log(px, z);
}

type N = [number[] | undefined, { b: number }];
const nested: N[] = [[[7], { b: 1 }], [undefined, { b: 2 }]];
for (let [[a] = [9], { b }] of nested) {
  a = a * 2;
  b = b + a;
  console.log(a, b);
}

const fns: (() => number)[] = [];
for (let [v] of [[1], [2], [3]]) {
  fns.push(() => v);
  v = v * 10;
}
console.log(fns.map((f) => f()).join(" "));
console.log(JSON.stringify(pairs), JSON.stringify(ps), JSON.stringify(qs));

type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function user(fs: Op[]) {
  const other: Op = (n: number, f: F) => f(n) * 10;
  let r = 0;
  for (let [op] of [fs]) {
    op = other;
    r = op(1, (x) => x + 1);
  }
  return r;
}
console.log(user([(n: number, f: F) => f(n)]));
