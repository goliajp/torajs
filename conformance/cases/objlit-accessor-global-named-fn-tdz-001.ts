// A named function reading a top-level object literal with accessors
// before the binding is initialized throws ReferenceError; after it,
// the getter runs.
function r() {
  return o.v;
}
function w(x: number) {
  o.v = x;
}
try {
  console.log(r());
} catch (e) {
  console.log(e instanceof ReferenceError, e.constructor.name);
}
try {
  w(1);
} catch (e) {
  console.log(e instanceof ReferenceError, e.constructor.name);
}
let seen = 0;
const o = {
  get v() {
    return 42 + seen;
  },
  set v(x: number) {
    seen = x;
  },
};
console.log(r());
w(5);
console.log(r(), seen);
