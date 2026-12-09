// a primitive of another type stored by fill() into an inferred number array
function id(x) {
  return x;
}
const xs = [id(1), id(2)];
xs.fill(id("a"), 1);
console.log(xs.length, typeof xs[1], JSON.stringify(xs));
