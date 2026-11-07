// a class instance against a string / number / boolean arm joins to
// their union, in a declared slot or not
class C {
  x = 1;
}
const c = new C();
const far = process.argv.length > 100;
const near = process.argv.length > 0;

const either: C | string = far ? "s" : c;
console.log(typeof either);
const other: C | string = near ? "s" : c;
console.log(typeof other, other);

const plain = far ? "s" : c;
console.log(typeof plain);
const plain2 = near ? c : 7;
console.log(typeof plain2);

function show(v: C | number): string {
  return typeof v;
}
console.log(show(far ? 3 : c));
console.log(show(near ? 3 : c));

function pick(b: boolean): C | boolean {
  return b ? c : false;
}
console.log(typeof pick(true), typeof pick(false), pick(false));
