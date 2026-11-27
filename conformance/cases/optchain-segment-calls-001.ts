// every call of an optional chain's segment sits behind the one guard:
// a nullish base answers undefined for the whole segment, and the calls
// past the first one never see the missing value
const Z = process.argv.length > 99 ? 1 : 0;
function show(tag: string, v: unknown): void {
  console.log(tag, String(v), typeof v, v === undefined, v === null);
}
function mk(k: number): Set<number> | undefined {
  return k === 0 ? undefined : new Set([1, 2]);
}
function arr(k: number): number[] | undefined {
  return k === 0 ? undefined : [3, 1, 2];
}
function str(k: number): string | undefined {
  return k === 0 ? undefined : "a,b,c";
}
let n = 0;
function t(): number {
  n++;
  return n;
}
show("set-next-base", mk(Z)?.values().next());
show("set-next-hit", typeof mk(Z + 1)?.values().next());
show("set-add-has-base", mk(Z)?.add(5).has(5));
show("set-add-has-hit", mk(Z + 1)?.add(5).has(5));
show("arr-slice-sort-base", arr(Z)?.slice(0).sort());
show("arr-slice-sort-hit", arr(Z + 1)?.slice(0).sort());
show("arr-map-join-base", arr(Z)?.map((x) => x * 2).join("-"));
show("arr-map-join-hit", arr(Z + 1)?.map((x) => x * 2).join("-"));
show("str-split-join-base", str(Z)?.split(",").join("+"));
show("str-split-join-hit", str(Z + 1)?.split(",").join("+"));
show("args-base", arr(Z)?.concat([t()]).concat([t()]).join(","));
console.log("n", n);
show("args-hit", arr(Z + 1)?.concat([t()]).concat([t()]).join(","));
console.log("n", n);
for (let k = 0; k < 2; k++) {
  show("loop", typeof mk(Z + k)?.values().next());
  show("loop-has", mk(Z + k)?.add(k).has(1));
}
