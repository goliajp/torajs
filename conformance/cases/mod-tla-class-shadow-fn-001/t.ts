// a named function expression binds its own name inside it (§15.2.5),
// and a `var` in a for-of head binds the enclosing function's scope
// (§14.7.5.6, §10.2.11): neither reads the module's class K. A bare
// `for (K of xs)` head assigns the module's K, which raises while K is
// in its dead zone (§8.1.1.1 step 4, §14.7.5.7 step 6.g). bun reads
// and writes K early without raising
const seen: string[] = [];
const g = function K(): string {
  return typeof K;
};
seen.push("self " + g());
function viaVar(xs: number[]): string {
  for (var K of xs) {
  }
  return typeof K;
}
seen.push("var " + viaVar([1]));
function viaBare(xs: any[]): string {
  try {
    for (K of xs) {
    }
    return "bare wrote";
  } catch (e) {
    return "bare " + (e instanceof ReferenceError);
  }
}
seen.push(viaBare([1]));
class K {}
await 0;
seen.push("after " + viaVar([2]) + " " + g() + " " + typeof K);
export function report(): string {
  return seen.join(", ");
}
