// An arrow bound to a module const and only ever called, where one call
// runs before the declaration: the read of the binding throws, and the
// later calls see the arrow.
function early() {
  return late(1);
}
try {
  early();
} catch (e) {
  console.log(e instanceof ReferenceError);
}
const late = (n) => n + 100;
const twice = (n) => n * 2;
console.log(late(1), twice(21), typeof late(2));
