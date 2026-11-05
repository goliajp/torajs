// a binding of another K hides the module's class only in its own
// scope: the catch block's const covers that block, not the try block
// beside it, and a block's const covers that block, not the rest of
// the function (§14.2.2, §14.15.3). The module's K stays in its dead
// zone until the run reaches the declaration (§8.1.1.1 step 4); bun
// reads it early without raising
const seen: string[] = [];
try {
  seen.push("try " + typeof new K());
} catch (e) {
  const K = 0;
  seen.push("catch " + (e instanceof ReferenceError) + " " + K);
}
function f(inner: boolean): string {
  if (inner) {
    const K = "inner";
    return K;
  }
  return K.name;
}
try {
  seen.push(f(true));
  seen.push(f(false));
} catch (e) {
  seen.push("function " + (e instanceof ReferenceError));
}
for (let K = 0; K < 1; K++) {
  seen.push("loop " + K);
}
const p = (K: number): number => K + 1;
seen.push("param " + p(1));
class K {}
await 0;
seen.push("after " + f(false));
export function report(): string {
  return seen.join(", ");
}
