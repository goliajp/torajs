// §10.2.11 — an object literal with a getter and a setter, held by a typed
// `var` written ahead of its declaration, keeps the literal's own layout
o = { n: 1, get v(): number { return this.n; }, set v(x: number) { this.n = x; } };
console.log(o.v);
var o = { n: 5, get v(): number { return this.n * 2; }, set v(x: number) { this.n = x; } };
console.log(o.v);
o.v = 7;
console.log(o.v, o.n);

function readG(): number { return g.v; }
function setG(): void { g = { get v(): number { return 3; } }; }
setG();
console.log(readG());
var g = { get v(): number { return 4; } };
console.log(readG());

function body(): string {
  s = { k: "a", get up(): string { return this.k.toUpperCase(); } };
  const before = s.up;
  var s = { k: "b", get up(): string { return this.k.toUpperCase() + "!"; } };
  return before + s.up;
}
console.log(body());
