// a binding later stored a literal of another kind holds that value in
// a nested array literal's callback
let k = 1;
k = "s";
console.log([[k]].map((a) => a[0]).join());
console.log([[k, k]].map((a) => a[0] + a[1]).join());
console.log([k].map((x) => x + 1).join());

let b = "t";
b = false;
console.log([[b]].map((a) => typeof a[0]).join());

let u = 2;
u = 3;
console.log([[u, u + 1]].map((a) => a[0] * a[1]).join());

function f(): string {
  let m = 0;
  m = "inner";
  return [[m]].map((a) => a[0]).join();
}
console.log(f());
