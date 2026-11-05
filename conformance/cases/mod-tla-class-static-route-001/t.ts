// a static method call and an instanceof whose right side is the
// module's class K, read before the run reaches the declaration, raise
// the ReferenceError (§8.1.1.1 step 4); instanceof evaluates its left
// side first (§13.10.1), so mk runs before the raise. After the
// declaration both answer as usual. bun reads K early without raising
const seen: string[] = [];
let side = 0;
function mk(): object {
  side++;
  return {};
}
const early = (n: number): number => K.twice(n);
const probe = (x: object): boolean => x instanceof K;
try {
  seen.push("static " + K.twice(2));
} catch (e) {
  seen.push("static " + (e instanceof ReferenceError));
}
try {
  seen.push("closure " + early(2));
} catch (e) {
  seen.push("closure " + (e instanceof ReferenceError));
}
try {
  seen.push("instanceof " + (mk() instanceof K));
} catch (e) {
  seen.push("instanceof " + (e instanceof ReferenceError) + " side " + side);
}
class K {
  static twice(n: number): number {
    return n * 2;
  }
}
await 0;
seen.push("after " + early(3) + " " + probe(new K()) + " " + probe(mk()) + " " + K.twice(5) + " side " + side);
export function report(): string {
  return seen.join(", ");
}
