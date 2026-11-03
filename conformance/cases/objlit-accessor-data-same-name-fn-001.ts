// §13.2.5.5 — a literal's members are defined in source order, so a
// later data member replaces an earlier accessor of its name and a
// later accessor replaces an earlier data member, each in the place
// the first one took: top-level literals a function reads
const a = { get x() { return 1; }, x: 9, y: 2 };
const b = { x: 9, get x() { return 5; }, y: 3 };
const c = { y: 4, set x(v: number) { console.log("set", v); }, x: 6, get z() { return 8; } };
function ra() { return a.x + a.y; }
function rb() { return b.x + b.y; }
function rc() {
  c.x = 7;
  return c.x + c.y + c.z;
}
console.log(ra(), Object.keys(a).join(","));
console.log(rb(), Object.keys(b).join(","));
console.log(rc(), Object.keys(c).join(","));
