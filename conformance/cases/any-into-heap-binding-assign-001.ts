// an any value assigned to a binding of a heap type, at the top level,
// in a function and from a closure, is held as it is
const vals: any[] = [new Map<string, number>([["k", 1]]), 5, "ab", null, 10n];
let top: Map<string, number> = new Map<string, number>();
function local(a: any): void {
  let v: Map<string, number> = new Map<string, number>();
  v = a;
  try {
    console.log("local", typeof v, v.size);
  } catch (e: any) {
    console.log("local throws", e instanceof TypeError);
  }
}
function viaClosure(a: any): void {
  let v: bigint = 1n;
  const set = (): void => {
    v = a;
  };
  set();
  try {
    console.log("closure", typeof v, v + 1n);
  } catch (e: any) {
    console.log("closure throws", e instanceof TypeError);
  }
}
for (const a of vals) {
  top = a;
  try {
    console.log("top", typeof top, top.get("k"));
  } catch (e: any) {
    console.log("top throws", e instanceof TypeError);
  }
  local(a);
  viaClosure(a);
}
