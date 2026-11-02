// §10.2.11 — a typed `var` written ahead of its declaration holding an
// array whose first element is null, undefined or an empty array keeps
// the layout of the element the literal's lowering anchors on
a = [null, { k: 1, get v(): number { return this.k; } }];
console.log(a[1]!.v, a[0]);
var a = [null, { k: 3, get v(): number { return this.k + 1; } }];
console.log(a[1]!.v, a.length);

function undef(): string {
  b = [undefined, { k: 1, get v(): number { return this.k * 2; } }];
  const before = b[1]!.v;
  var b = [undefined, { k: 4, get v(): number { return this.k * 2; } }];
  return before + " " + b[1]!.v + " " + typeof b[0];
}
console.log(undef());

function nested(): string {
  c = [[], [{ k: 1, get v(): number { return this.k; } }]];
  const before = c[1][0].v + " " + c[0].length;
  var c = [[], [{ k: 2, get v(): number { return this.k * 10; } }]];
  return before + " " + c[1][0].v;
}
console.log(nested());

function fns(): string {
  d = { k: 1, get v(): number { return this.k; }, fs: [(n: number): number => n + 1] };
  const before = d.v + d.fs[0](1);
  var d = { k: 2, get v(): number { return this.k; }, fs: [(n: number): number => n * 3, (n: number): number => n - 1] };
  return before + " " + d.v + " " + d.fs[0](2) + " " + d.fs[1](2);
}
console.log(fns());
