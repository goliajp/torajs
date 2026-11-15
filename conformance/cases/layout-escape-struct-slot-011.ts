// An object type laid out as a class: a cell of another layout held by
// a value of the object type is released by its own layout.
class K {
  k = "";
}
type P = { b: { k: string } };
function mk(): { b: any } {
  return { b: { k: 5 } };
}
function run(): void {
  const h = mk();
  const q: P = h;
  const inner = q.b;
  console.log(typeof inner.k, inner === h.b);
}
run();
run();
const kk = new K();
kk.k = "s";
console.log(kk.k, Object.keys(kk).length);
