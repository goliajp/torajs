// a class expression extending the module's class K reads K only when
// the expression is evaluated (§15.7.14 step 8): an arm the conditional
// does not take, or an arrow nobody calls, reads nothing. One that is
// evaluated before the run reaches K's declaration raises (§8.1.1.1
// step 4). bun reads K early without raising
const seen: string[] = [];
{
  const C = false ? class extends K {} : null;
  seen.push("untaken " + String(C));
}
function f(): number {
  const mk = (): any => class extends K {};
  return 1;
}
seen.push("uncalled " + f());
try {
  const D = true ? class extends K {} : null;
  seen.push("taken " + typeof D);
} catch (e) {
  seen.push("taken " + (e instanceof ReferenceError));
}
class K {
  v: number = 3;
}
function g(): number {
  const E = true ? class extends K {} : null;
  return E === null ? 0 : new E().v;
}
await 0;
seen.push("after " + g());
export function report(): string {
  return seen.join(", ");
}
