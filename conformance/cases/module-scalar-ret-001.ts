// A function returning a module binding: the return is the binding's
// type when every store into it, anywhere in the program, keeps that
// type, and stays dynamic when some store does not.
let counter = 0;
function bump() {
  counter += 1;
  return counter;
}
function reset() {
  counter = 0;
}

let label = "a";
function grow() {
  label = label + "b";
  return label;
}

// a store of another type elsewhere: the return holds whatever is there
let mixed = 1;
function readMixed() {
  return mixed;
}
const setMixed = (v) => {
  mixed = v;
};

// a destructuring store settles nothing
let pair = 0;
function readPair() {
  return pair;
}

// a `var` reads undefined before its initializer runs
function readEarly() {
  return early;
}
console.log(readEarly());
var early = 5;

// a store inside a closure counts like any other
let total = 0;
function readTotal() {
  return total;
}
[1, 2, 3].forEach((x) => {
  total = total + x;
});

const K = 10;
function scaled() {
  return K * 2;
}

console.log(bump(), bump(), bump() + 1);
reset();
console.log(bump() * 10, typeof bump());
console.log(grow(), grow().length);
console.log(readMixed() + 1);
setMixed("s");
console.log(readMixed() + 1);
[pair] = ["p"];
console.log(readPair() + 1);
console.log(readEarly(), readTotal() + 1, scaled() + 1);
