// catch parameters, JSON.parse results, Map<string, any> reads and
// for-of elements bound to heap types hold the value as it is
function caught(x: any): void {
  try {
    throw x;
  } catch (e) {
    const v: Map<string, number> = e;
    try {
      console.log("catch", typeof v, v.size);
    } catch (t: any) {
      console.log("catch throws", t instanceof TypeError);
    }
  }
}
caught(new Map<string, number>([["k", 1]]));
caught(5);
caught("ab");
for (const s of ["5", '"ab"', "null", "{}"]) {
  const d: Date = JSON.parse(s);
  try {
    console.log("json", typeof d, d.getTime());
  } catch (t: any) {
    console.log("json throws", t instanceof TypeError);
  }
}
const mm = new Map<string, any>();
mm.set("a", 3n);
mm.set("b", 3);
for (const k of ["a", "b"]) {
  const v: bigint = mm.get(k);
  try {
    console.log("mapget", typeof v, v * 2n);
  } catch (t: any) {
    console.log("mapget throws", t instanceof TypeError);
  }
}
const xs: any[] = [new Set<number>([1]), 2, null];
for (const e of xs) {
  const v: Set<number> = e;
  try {
    console.log("forof", typeof v, v.has(1));
  } catch (t: any) {
    console.log("forof throws", t instanceof TypeError);
  }
}
