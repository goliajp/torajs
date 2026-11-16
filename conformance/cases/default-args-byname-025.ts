// a plain function called through an alias evaluates its own default
// that closes over a top-level name
const tag = "t";
function f(g = () => tag) { return g(); }
const r = f;
console.log(r());
console.log(f(), r(() => "given"));
const fs: any[] = [f];
console.log(fs[0]());
