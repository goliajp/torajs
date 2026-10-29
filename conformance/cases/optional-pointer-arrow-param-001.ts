// Optional string parameters left out of calls bind undefined.
const g = (o?: string) => (o ?? "d").length;
console.log(g(), g("ab"));
const h = function (a: number, o?: string): string {
  return o === undefined ? "u" + a : o + a;
};
console.log(h(1), h(2, "x"), h(3, undefined));
const two = (a?: string, b?: string) => `${a ?? "-"}${b ?? "-"}`;
console.log(two(), two("p"), two("p", "q"));
type S = (o?: string) => string;
const viaAlias: S = (o) => typeof o;
console.log(viaAlias(), viaAlias("z"));
function outer(n: number) {
  const inner = (o?: string) => (o ?? "n").repeat(n);
  return inner() + inner("y");
}
console.log(outer(2));
const call = (f: (o?: string) => number) => f() + f("abc");
console.log(call(g));
const sameLen = (o?: string) => o?.length;
console.log(sameLen(), sameLen("four"));
const mixed = (n?: number, s?: string) => [n, s];
console.log(mixed(), mixed(1), mixed(1, "s"));
