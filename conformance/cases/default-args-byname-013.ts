// a default closing over a top-level name reads that name even when the
// call sits in a function with a local of the same name: the default
// belongs to the callee's scope, not the caller's
const tag = "top";
class C {
  m(f = () => tag) {
    return f();
  }
}
function h() {
  const tag = "inner";
  return new C().m() + "," + tag;
}
console.log(h());
console.log(new C().m());
function k(g = () => tag) {
  return g();
}
function h2() {
  const tag = "inner";
  return k() + "," + tag;
}
console.log(h2());
