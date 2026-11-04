// a binding the program spells with a leading `__` has a temporal dead
// zone like any other let / const: reading it before its declaration
// throws a ReferenceError
try {
  console.log(__x);
} catch (e) {
  console.log(e instanceof ReferenceError);
}
let __x = 5;
function g() {
  return __y;
}
const __y = [1, 2][1];
console.log(g(), __x);
