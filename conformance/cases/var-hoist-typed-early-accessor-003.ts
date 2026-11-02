// §10.2.11 — a typed `var` written ahead of its declaration holding an
// array of literals with a getter keeps the element layout they lower to
a = [{ k: 1, get v(): number { return this.k; } }];
console.log(a[0].v);
var a = [{ k: 3, get v(): number { return this.k + 1; } }];
console.log(a[0].v, a.length);

function body(): string {
  b = [{ k: 1, get v(): number { return this.k; } }];
  const before = b[0].v;
  var b = [{ k: 3, get v(): number { return this.k + 1; } }, { k: 5, get v(): number { return this.k; } }];
  return before + " " + b[0].v + " " + b[1].v + " " + b.length;
}
console.log(body());

function field(): string {
  c = { list: [{ k: 1, get v(): number { return this.k; } }] };
  const before = c.list[0].v;
  var c = { list: [{ k: 2, get v(): number { return this.k * 10; } }] };
  return before + " " + c.list[0].v;
}
console.log(field());
