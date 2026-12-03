// A var read before its declaration reads undefined (§14.3.2): its
// square is NaN, and every comparison with that square is false.
console.log(z * z, Number.isNaN(z * z), z * z < 1, z * z >= 1);
var z: number = 3;
console.log(z * z, z * z < 10);
function f(): string {
  const sq = w * w;
  const lt = w * w < v * v;
  const gt = v * v > w * w;
  const le = w * w <= 4;
  var w: number = 2;
  var v: number = 5;
  return `${sq} ${lt} ${gt} ${le} | ${w * w} ${w * w < v * v} ${v * v > w * w}`;
}
console.log(f());
