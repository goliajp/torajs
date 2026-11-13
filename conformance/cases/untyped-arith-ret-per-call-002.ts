// An untyped function returning an object literal with an arithmetic
// field: each call's instantiation names the field's type from the
// arguments it binds, so the object reads back as the one built.

function shape(w, h) {
  return { w, h, area: w * h };
}
const s = shape(3, 4);
console.log(s.w, s.h, s.area, s.area + 0.5);
const f = shape(2.5, 2);
console.log(f.w, f.h, f.area);
const t = shape(3n, 4n);
console.log(t.w, t.h, t.area, typeof t.area, t.area * 2n);
const m = shape("6", 7);
console.log(m.w, typeof m.w, m.area);
console.log(JSON.stringify(shape(5, 6)));

// an array parameter's element, read by index
function first(xs) {
  return xs[0];
}
console.log(first([3, 4]), first([2.5]), first(["a", "b"]), first([7n]));
const e: number[] = [];
console.log(first(e));
console.log(first([10, 20]) + 1);
