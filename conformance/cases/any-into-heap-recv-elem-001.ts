// an element of a Map[] that an any value was written into, and an
// element of an any[] bound to Map[], read as the receiver of a method
// call: the value is whatever was written, so the call follows it
function pick(k: string): any {
  if (k === "num") return 5;
  if (k === "str") return "ab";
  if (k === "null") return null;
  return new Map<string, number>([["k", 1]]);
}
function elem(k: string): void {
  const xs: Map<string, number>[] = [new Map<string, number>()];
  xs[0] = pick(k);
  console.log(k, "elem", typeof xs[0]);
  try {
    console.log(k, "elem get", xs[0].get("k"));
  } catch (e: any) {
    console.log(k, "elem throws", e instanceof TypeError);
  }
}
function bound(k: string): void {
  const xs: any[] = [pick(k)];
  const ys: Map<string, number>[] = xs;
  const v = ys[0];
  console.log(k, "bound", typeof v);
  try {
    console.log(k, "bound has", v.has("k"));
  } catch (e: any) {
    console.log(k, "bound throws", e instanceof TypeError);
  }
}
for (const k of ["map", "num", "str", "null"]) {
  elem(k);
  bound(k);
}
