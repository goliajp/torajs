// a plain function whose value escapes (call, apply, bind, an object
// field) evaluates its own default that closes over a top-level name
const tag = "t";
function f(g = () => tag) {
  return g();
}
console.log(f.call(null), f.apply(null, []), f.bind(null)());
const o = { f };
console.log(o.f(), f(() => "given"));
