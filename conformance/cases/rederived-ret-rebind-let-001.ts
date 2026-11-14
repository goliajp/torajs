// A `let` initialized by a call to an untyped function, then rebound
// to a call of the same function that answers another type.

function scale(x, k) {
  return x * k;
}

let r = scale(1, 2);
console.log(r, typeof r);
r = scale(1n, 2n);
console.log(r, typeof r);
r = scale(3, 4);
console.log(r + 1);

function cat(a, b) {
  return a + b;
}

let s = cat(1, 2);
console.log(s, typeof s);
s = cat("a", "b");
console.log(s, typeof s, s.length);
