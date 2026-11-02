// a store into a named function expression's own name widens no outer binding of that name
let xs = [1, 2];
const ys: number[] = xs;
const g = function xs() {
  xs = [null, 1];
};
try {
  g();
} catch (e) {
  console.log("TE", e instanceof TypeError);
}
xs[0] = 7;
console.log(ys[0], xs.length);
