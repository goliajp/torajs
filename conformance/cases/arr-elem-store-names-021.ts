// a primitive of another type stored by splice() into an inferred number array
function id(x) {
  return x;
}
const xs = [id(1), id(2)];
xs.splice(1, 0, id("a"));
console.log(xs.length, typeof xs[1], JSON.stringify(xs));
