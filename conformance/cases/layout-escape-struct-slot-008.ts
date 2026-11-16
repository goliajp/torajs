// Two comparisons of the same pair of types, `{ b: any }` against
// `{ b: { k: number } }`: one of an object literal the slot lays out
// itself, one of another value. The literal's comparison leaves the
// other's note in place, so `arr[0]`, which holds `h`, reads `b` by
// name.
const x: any = JSON.parse('{"k":7}');
function mkh(): { b: any } {
  return { b: JSON.parse('{"z":1,"k":8}') };
}
const h = mkh();
const arr: { b: { k: number } }[] = [];
const a: { b: { k: number } } = { b: x };
arr[0] = h;
console.log(typeof arr[0].b);
console.log(arr[0].b.k, a.b.k);
console.log(arr[0] === h, a.b === x);
