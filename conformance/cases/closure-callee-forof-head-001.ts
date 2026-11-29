// A `for … of` head called with an arrow: the arrow takes the
// parameter types of the source's element type as written.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function opTop(n: number, a: (s: string) => string) { return a("v" + n); }
function constHead(fs: Op[]) {
  let r = 0;
  for (const op of fs) { r = op(1, (x) => x + 1); }
  return r;
}
function letHead(fs: Array<Op>) {
  let r = 0;
  for (let op of fs) { r += op(2, (x) => x * 3); }
  return r;
}
function captured(fs: Op[]) {
  let r = 0;
  for (const op of fs) { const g = () => op(1, (x) => x + 1); r = g(); }
  return r;
}
function nested(fs: Op[]) {
  let r = 0;
  for (let i = 0; i < 3; i++) { for (const op of fs) { r = op(i, (x) => x + 1); } }
  return r;
}
const ops: Op[] = [(n: number, f: F) => f(n), (n: number, f: F) => f(n) * 10];
let top = 0;
for (const op of ops) { top += op(1, (x) => x + 0.5); }
console.log(constHead(ops), letHead(ops), captured(ops), nested(ops), top);
console.log(opTop(2, (s) => s + "!"));
