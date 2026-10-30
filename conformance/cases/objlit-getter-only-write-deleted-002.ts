// Strict code: a write to a getter-only accessor throws TypeError after
// the right-hand side runs, also when that value is a fresh heap value;
// after the accessor is deleted the write defines a data property.
const b = { get p() { return 1; } };
try { b.p = 2; console.log("no throw"); } catch (e) { console.log(e instanceof TypeError, b.p); }
delete (b as any).p;
b.p = 4;
console.log(b.p);
const h = { get arr() { return [0]; } };
let made = 0;
function mk(): number[] { made++; return [1, 2, 3]; }
try { h.arr = mk(); console.log("no throw"); } catch (e) { console.log(e instanceof TypeError, made, h.arr.length); }
for (let i = 0; i < 3; i++) {
  try { h.arr = [i, i]; } catch (e) { made += 10; }
}
console.log(made);
delete (h as any).arr;
h.arr = mk();
console.log(h.arr.length, made);
