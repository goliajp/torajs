// §10.2.11, §13.2.5.5 — a typed `var` written ahead of its declaration
// holding a literal with a spread and a getter keeps the layout the
// literal lowers to
const b = { y: 2 };
o = { ...b, get x(): number { return 5; } };
console.log(o.x, o.y);
var o = { ...b, get x(): number { return 6; } };
console.log(o.x, o.y);

function body(): string {
  p = { ...b, z: 1, get x(): number { return this.z * 7; } };
  const before = p.x;
  var p = { ...b, z: 4, get x(): number { return this.z * 7; } };
  return before + " " + p.x + " " + p.y;
}
console.log(body());
