// a local named `undefined` is a value the call writes, not an omitted argument
class A {
  m(x = 1) {
    return "A" + x;
  }
}
class B {
  m(x = 2) {
    return "B" + x;
  }
}
function shadowed(a: A) {
  let undefined = 7;
  return a.m(undefined);
}
function global(a: A) {
  return a.m(undefined);
}
function viaParam(a: A, undefined: number) {
  return a.m(undefined);
}
console.log(shadowed(new A()), shadowed(new B()));
console.log(global(new A()), global(new B()));
console.log(viaParam(new A(), 8), viaParam(new B(), 9));
function plain(x = 5) {
  return x;
}
function plainShadowed() {
  let undefined = 3;
  return plain(undefined);
}
console.log(plain(undefined), plainShadowed());
function captured(a: A) {
  let undefined = 6;
  const call = () => a.m(undefined);
  return call();
}
function blockShadowed(a: A) {
  {
    let undefined = 4;
    return a.m(undefined);
  }
}
console.log(captured(new A()), captured(new B()));
console.log(blockShadowed(new A()), blockShadowed(new B()));
