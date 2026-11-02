// §13.15.2 — a compound assignment ahead of a typed `var`'s declaration
// reads the binding's undefined: NaN
x += 1;
console.log(x);
var x: number = 2;
console.log(x);
y -= 3;
console.log(y);
var y: number = 1;
console.log(y);
function f(): number {
  z *= 2;
  const before = z;
  var z: number = 4;
  return before + z;
}
console.log(f());
