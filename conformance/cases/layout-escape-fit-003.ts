// A declared return of an object whose `b` is `any` only by the
// return type of the function that made it is admitted.
type P = { b: { k: number } };
function mkh(): { b: any } {
  return { b: { k: 8 } };
}
function f(): P {
  return mkh();
}
console.log(f().b.k);
