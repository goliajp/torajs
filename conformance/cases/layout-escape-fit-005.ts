// A call's result held in a local, then stored at an annotated
// binding and a declared return: the `any` under `b` is known from the
// call's return type only, so neither is refused.
type P = { b: { k: number } };
function mkh(): { b: any } {
  return { b: { k: 9 } };
}
const s = mkh();
const q: P = s;
function f(): P {
  const t = mkh();
  return t;
}
console.log(q.b.k, f().b.k);
