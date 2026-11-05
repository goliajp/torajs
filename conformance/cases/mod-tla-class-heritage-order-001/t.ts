// a class expression's heritage is evaluated in order (§15.7.14 step
// 8): the call before the read of the module's class K runs, then the
// read raises, K being in its dead zone until the run reaches its
// declaration (§8.1.1.1 step 4). Node agrees; bun takes the arm.
const seen: string[] = [];
function log(s: string): number {
  seen.push(s);
  return 0;
}
try {
  const D = true ? class extends (log("h"), K) {} : null;
  seen.push("taken " + typeof D);
} catch (e) {
  seen.push("raised " + (e instanceof ReferenceError));
}
class K {
  v: number = 3;
}
await 0;
export function report(): string {
  return seen.join(", ");
}
