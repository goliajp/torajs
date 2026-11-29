// A `for … of` head over a literal, a tuple, or read through a
// destructuring head: the arrow handed to it takes the parameter
// types the closures in the source write.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function opTop(n: number, a: (s: string) => string) { return a("v" + n); }
function literal() {
  let r = 0;
  for (const op of [(n: number, f: F) => f(n), (n: number, f: F) => f(n) * 10]) {
    r += op(1, (x) => x + 1);
  }
  return r;
}
function tuple() {
  const t: [Op, Op] = [(n: number, f: F) => f(n), (n: number, f: F) => f(n) * 10];
  let r = 0;
  for (const op of t) { r += op(1, (x) => x + 1); }
  return r;
}
function arrayPattern() {
  let r = 0;
  for (const [op] of [[(n: number, f: F) => f(n)]]) { r = op(1, (x) => x + 1); }
  return r;
}
function objectPattern(os: { op: Op }[]) {
  let r = 0;
  for (const { op } of os) { r = op(1, (x) => x + 1); }
  return r;
}
function index(fs: Op[]) {
  const op = fs[0];
  return op(1, (x) => x + 1) + fs[1](1, (x) => x + 1);
}
const both: Op[] = [(n: number, f: F) => f(n), (n: number, f: F) => f(n) * 10];
console.log(literal(), tuple(), arrayPattern(), objectPattern([{ op: both[0] }]), index(both));
console.log(opTop(2, (s) => s + "!"));
