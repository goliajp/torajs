// a write's right-hand side runs before the write raises (§13.15.2):
// a `yield` there suspends the generator it is written in, and the
// write raises once the generator resumes, while the binding declared
// later in the body or in a later switch clause is still in its dead
// zone (-1 marks the ReferenceError)
function* body(): Generator<number, number, number> {
  try {
    x = yield 1;
  } catch (e) {
    return e instanceof ReferenceError ? -1 : -2;
  }
  let x = 0;
  return x;
}
function* clause(n: number): Generator<number, number, number> {
  switch (n) {
    case 0:
      try {
        y = (yield 2) + 1;
      } catch (e) {
        return e instanceof ReferenceError ? -1 : -2;
      }
    case 1:
      let y = 10;
      y = (yield 3) + y;
      return y;
  }
  return -3;
}
const b = body();
const c0 = clause(0);
const c1 = clause(1);
const out: string[] = [];
out.push(String(b.next(0).value), String(b.next(5).value));
out.push(String(c0.next(0).value), String(c0.next(5).value));
out.push(String(c1.next(0).value), String(c1.next(5).value));
console.log(out.join(" "));
