// A top-level `let` / `var` initialized with `JSON.parse(text)` into an
// `any` slot is one binding for the whole program: a function's write
// is what the next read sees, from any body.

let count: any = JSON.parse("1");
var label: any = JSON.parse('"a"');

function bump() {
  count = count + 1;
  label = label + "b";
}
function read() {
  return [count, label];
}

console.log(read());
bump();
console.log(count, label);
bump();
console.log(read());
