// a class expression whose heritage reads the module's class K inside a
// larger expression reads K only when the class expression is evaluated
// (§15.7.14 step 8): an arm the conditional does not take reads
// nothing; one evaluated before the run reaches K's declaration raises
// (§8.1.1.1 step 4)
const seen: string[] = [];
function id<T>(c: T): T {
  return c;
}
{
  const C = false ? class extends id(K) {} : null;
  seen.push("call " + String(C));
}
{
  const C = false ? class extends (0, K) {} : null;
  seen.push("comma " + String(C));
}
try {
  const D = true ? class extends id(K) {} : null;
  seen.push("taken " + typeof D);
} catch (e) {
  seen.push("taken " + (e instanceof ReferenceError));
}
class K {
  v: number = 3;
}
function g(): number {
  const E = true ? class extends id(K) {} : null;
  const F = class extends (0, K) {};
  return (E === null ? 0 : new E().v) + new F().v;
}
await 0;
seen.push("after " + g());
export function report(): string {
  return seen.join(", ");
}
