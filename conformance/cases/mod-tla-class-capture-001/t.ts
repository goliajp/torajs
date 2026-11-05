// t awaits, so its statements wait in a run function while Y is
// defined ahead of them; a class declared in a function that reads the
// function's local is a value made per call (§15.7.14), and the
// module's evaluation still settles and lets the entry run
const seen: string[] = [];
class Y {
  w: number = 4;
}
function f(): number {
  const a = 2;
  class X2 {
    m(): number {
      return a;
    }
  }
  return new X2().m();
}
seen.push("before " + f());
await 0;
seen.push("after " + f() + " " + new Y().w);
export function report(): string {
  return seen.join(", ");
}
