// §10.2.11: a default's closure over its own parameter next to a body
// `var` of the same name, a later write, a later parameter's default
// calling it, and the async forms: an immediately called closure runs
// while the parameter is uninitialized, which an async function turns
// into a rejection.

function probe(label: string, run: () => any) {
  try {
    console.log(label, run());
  } catch (e) {
    console.log(label, e instanceof ReferenceError);
  }
}
function shadow(f = () => typeof f) {
  var f: any;
  return f();
}
probe("body-var-redeclared", () => shadow());
function shadow2(f: any = () => f) {
  var f: any = 5;
  return [typeof f, f];
}
probe("body-var-assigned", () => shadow2());
function shadow3(f: any = () => f) {
  var g = f;
  f = 7;
  return g();
}
probe("closure-sees-later-write", () => shadow3());
function both(f: any = () => [typeof f, typeof g], g: any = () => typeof f) {
  return f().join(",") + "," + g();
}
probe("self-and-later", () => both());
function mid(f: any = () => f, a: any = f()) {
  return a === f;
}
probe("called-by-later-default", () => mid());
function sideEffect(f: any = (console.log("eval"), () => typeof f)) {
  return f();
}
probe("comma", () => sideEffect());
function asyncIife(f: any = (async () => f)()) {
  return f;
}
const p = asyncIife();
p.then(
  () => console.log("async-iife resolved"),
  (e: any) => console.log("async-iife rejected", e instanceof ReferenceError),
);
async function asyncSelf(f: any = (() => f)()) {
  return f;
}
asyncSelf().then(
  () => console.log("async-decl resolved"),
  (e: any) => console.log("async-decl rejected", e instanceof ReferenceError),
);
async function asyncSelf2(f: any = (function () { return f; })()) {
  return f;
}
asyncSelf2().then(
  () => console.log("async-decl-fn resolved"),
  (e: any) => console.log("async-decl-fn rejected", e instanceof ReferenceError),
);
function sep(f: any = () => f) {
  var g = f;
  var f: any = 5;
  return g() === g;
}
console.log("sep", sep());
function sepTyped(f: () => any = () => f) {
  var g = f;
  var f: () => any = () => 5;
  return g() === g;
}
console.log("sep-typed", sepTyped());
function sepTypedUntypedVar(f: () => any = () => f) {
  var g = f;
  var f = () => 5;
  return [g() === g, f()];
}
console.log("sep-typed-untyped-var", sepTypedUntypedVar());
function typedNoVar(f: () => any = () => f) {
  return f() === f;
}
console.log("typed-no-var", typedNoVar());
function typedSelfAndLater(f: () => any = () => f, r: () => any = () => f) {
  var g = f;
  var f: () => any = () => 6;
  return [g() === g, r() === g, f()];
}
console.log("typed-self-and-later", typedSelfAndLater());
function typedLater(r: () => any = () => f, f: () => any = () => 3) {
  var f = () => 4;
  return [r()(), f()];
}
console.log("typed-later", typedLater());
const arrowTyped = (f: () => any = () => f) => {
  var g = f;
  var f: () => any = () => 7;
  return g() === g;
};
console.log("arrow-typed", arrowTyped());
