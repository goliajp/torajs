// A `for … of` head named like a function declaration elsewhere is
// called with its own element's signature, not the declaration's.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: string) => string) { return a("v" + n); }
function literal() {
  let r = 0;
  for (const op of [(n: number, f: F) => f(n)]) { r = op(1, (x) => x + 1); }
  return r;
}
function annotated(fs: Op[]) {
  let r = 0;
  for (let op of fs) { r = op(1, (x) => x + 1); }
  return r;
}
function tuple() {
  const t: [Op, Op] = [(n: number, f: F) => f(n), (n: number, f: F) => f(n) * 10];
  let r = 0;
  for (const op of t) { r += op(1, (x) => x + 1); }
  return r;
}
function objectPattern(os: { op: Op }[]) {
  let r = 0;
  for (const { op } of os) { r = op(1, (x) => x + 1); }
  return r;
}
const fs: Op[] = [(n: number, f: F) => f(n)];
console.log(literal(), annotated(fs), tuple(), objectPattern([{ op: fs[0] }]));
console.log(op(2, (s) => s + "!"));
