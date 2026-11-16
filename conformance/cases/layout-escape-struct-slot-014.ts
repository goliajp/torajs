// An object literal stored into a dictionary slot: each of its values
// is compared against the slot's value type on its own, and a value
// whose field is `any` is noted like any other, so `d.p.b` is read by
// name from the cell `h` holds.
function mkh(): { b: any } {
  return { b: 5 };
}
const h = mkh();
const d: { [key: string]: { b: { k: number } } } = { p: h };
const v = d.p;
console.log(typeof v.b);
console.log(v === h, v.b === h.b);
const e: { [key: string]: { b: { k: number } } } | number = { p: h };
if (typeof e !== "number") {
  console.log(typeof e.p.b, e.p === h);
}
