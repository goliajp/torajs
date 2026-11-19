// An indirect eval whose text holds a generator function expression, at
// the top level and inside a function, in a sloppy script
// (§19.2.1.1 step 3).

(0, eval)("[function*(){}]");
console.log("top");
function f() {
  (0, eval)("[function*(){}]");
}
f();
console.log("fn");
