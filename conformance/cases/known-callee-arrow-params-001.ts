// An arrow bound to a module const and only ever called takes its
// parameter types from the arguments the calls pass; one that escapes,
// or is passed values of different types, keeps them dynamic.
const twice = (n) => n * 2;
const join = (a, b) => a + "-" + b;
const big = (x) => x * 3n;

// passed values of two types: dynamic
const mixed = (v) => v + v;

// escapes as a value: other callers may pass anything
const inc = (n) => n + 1;
const fns = [inc];

// a parameter stored into keeps whatever is stored
const bump = (n) => {
  n = n + "!";
  return n;
};

// a call that leaves a parameter out passes undefined
const opt = (a, b) => [a, b];

// a default fills the left-out argument
const dflt = (a = 5) => a + 1;

// a `let` may be rebound to another function
let swap = (n) => n * 10;

console.log(twice(21), twice(0.5), typeof twice(1));
console.log(join("a", "b"), join("x", "y").length);
console.log(big(2n), typeof big(1n));
console.log(mixed(1), mixed("s"));
console.log(fns[0]("1"), inc(1));
console.log(bump(1), bump(2));
console.log(opt(1, 2), opt(3));
console.log(dflt(1), dflt());
console.log(swap(2));
swap = (n) => n + "?";
console.log(swap(2));
