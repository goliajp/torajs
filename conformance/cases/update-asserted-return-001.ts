// A function without a return annotation that returns a `string` or
// `boolean` binding an update under `as any` stepped answers what the
// binding holds, a number (§13.4.2.1 / §13.4.3.1), not a value of the
// annotation.
function fromLet() {
  let k: string = "5";
  (k as any)++;
  return k;
}
console.log(fromLet(), typeof fromLet());

function fromParam(k: string) {
  (k as any)--;
  return k;
}
console.log(fromParam("5"), typeof fromParam("5"));

function fromFlag(b: boolean) {
  ++(b as any);
  return b;
}
console.log(fromFlag(true), typeof fromFlag(false));

function untouched(k: string, n: number) {
  n++;
  return k + n;
}
console.log(untouched("a", 1), typeof untouched("b", 2));
