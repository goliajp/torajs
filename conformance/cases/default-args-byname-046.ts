// a nested declaration whose default reads a top-level name, called directly
const tag = "t";
function o() {
  const k = 1;
  function f(g = () => tag) {
    return g() + k;
  }
  return f();
}
console.log(o());
