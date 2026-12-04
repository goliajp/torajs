// an any value asserted to a heap type is the value as it is: the
// assertion converts nothing, so reads through it follow the value
function pick(k: string): any {
  if (k === "map") return new Map<string, number>([["k", 1]]);
  if (k === "big") return 10n;
  if (k === "num") return 5;
  if (k === "str") return "ab";
  return null;
}
const keys = ["map", "big", "num", "str", "null"];
for (const k of keys) {
  const a: any = pick(k);
  try {
    console.log(k, "as map", (a as Map<string, number>).get("k"));
  } catch (e: any) {
    console.log(k, "as map throws", e instanceof TypeError);
  }
  const b = a as bigint;
  try {
    console.log(k, "as bigint", typeof b, b + 1n);
  } catch (e: any) {
    console.log(k, "as bigint throws", e instanceof TypeError);
  }
  const m: Map<string, number> = a as Map<string, number>;
  try {
    console.log(k, "bound", typeof m, m.size);
  } catch (e: any) {
    console.log(k, "bound throws", e instanceof TypeError);
  }
}
let g: Date = new Date(0);
g = pick("num") as Date;
function show(): void {
  try {
    console.log("global", typeof g, g.getTime());
  } catch (e: any) {
    console.log("global throws", e instanceof TypeError);
  }
}
show();
