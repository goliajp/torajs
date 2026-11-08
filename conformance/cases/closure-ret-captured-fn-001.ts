// A closure returning a captured function-typed binding hands back the
// function value itself: called directly, through an `any` binding, and
// through one more level of closure.

function viaAny() {
  let f: () => any = () => 5;
  const h = () => f;
  const g: any = h;
  return g()();
}
console.log("let-via-any", viaAny());
function typedCall(k: number) {
  let f: () => any = () => k;
  const h = () => f;
  return h()();
}
console.log("let-typed-call", typedCall(6));
function varTyped() {
  var f: () => any = () => 7;
  const h = () => f;
  return h()();
}
console.log("var-typed-call", varTyped());
function fromAny(a: any) {
  const f: () => any = a;
  const h = () => f;
  return h()();
}
console.log("copy-of-any", fromAny(() => 8));
function nested() {
  let f: () => any = () => 9;
  const h = () => () => f;
  return h()()();
}
console.log("nested", nested());
function later() {
  var f: () => any;
  const h = () => f;
  f = () => 10;
  const g: any = h;
  return [h()(), g()()];
}
console.log("assigned-later", later());
function identity() {
  let f: () => any = () => 11;
  const h = () => f;
  return h() === f;
}
console.log("identity", identity());
