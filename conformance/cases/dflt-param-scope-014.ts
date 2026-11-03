// a parameter default of an arrow or function expression that writes a
// binding runs in the function itself on every call that leaves the
// argument undefined (ECMA-262 §10.2.11), whatever scope the binding is in
function assigns() {
  let n = 1;
  const s = (k = (n = 4)) => k;
  const r = s();
  return [n, r];
}
console.log("assignment default:", assigns());

function increments() {
  let n = 0;
  const f = function (k = n++) {
    return k;
  };
  const seen = [f(), f(undefined), f(7), f()];
  return [n, seen];
}
console.log("increment default:", increments());

function compound() {
  let total = 10;
  const add = (a: number, k = (total += a)) => k;
  add(1);
  add(2, 0);
  add(3);
  return total;
}
console.log("compound default reads a prior param:", compound());

let q = 1;
const top = (k = (q = 5)) => k;
console.log("top-level arrow:", top(), q);

let c = 0;
const count = (k = c++) => k;
count();
count(undefined);
count(7);
console.log("top-level counter:", c);
