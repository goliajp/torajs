// A direct eval inside a function body returning a generator function
// (§19.2.1.1).

function f() {
  return eval("(function*(){ yield 5; })");
}
console.log(f()().next().value);
