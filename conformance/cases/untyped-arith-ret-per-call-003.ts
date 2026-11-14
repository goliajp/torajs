// An untyped arrow whose body is arithmetic on its parameter, called
// with a Number and with a BigInt.

const twice = (n) => n * 2;
console.log(twice(21), twice(1.25), twice("4"));

const sq = (n) => n * n;
console.log(sq(9), sq(9n), sq(0.5));

function apply(g, x) {
  return g(x);
}
console.log(apply(twice, 5), apply(sq, 3n));
