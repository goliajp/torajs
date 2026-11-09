// forEach calls back with (value, name, headers) and the thisArg as
// this, reading the list again after each call (WebIDL §3.7.9.1), and
// the class answers Object.prototype.toString as "Headers" through
// @@toStringTag (WebIDL §3.7.3)
const h = new Headers([
  ["b", "2"],
  ["a", "1"],
  ["Set-Cookie", "x=1"],
  ["set-cookie", "y=2"],
]);
const ctx = { tag: "ctx" };
function show(this: any, value: string, name: string, parent: Headers): void {
  console.log(name, value, parent === h, this === ctx);
}
h.forEach(show, ctx);
h.forEach(function (value: string, name: string, parent: Headers) {
  console.log("expression", name, value, parent === h);
});
h.forEach((value, name) => {
  console.log("arrow", name, value);
});

const g = new Headers({ a: "1", b: "2" });
const order: string[] = [];
g.forEach((value, name) => {
  order.push(name + "=" + value);
  if (name === "a") {
    g.append("c", "3");
    g.delete("b");
  }
});
console.log(JSON.stringify(order));

console.log(Object.prototype.toString.call(h));
console.log(String(Object.prototype.toString.call(new Headers())));
console.log(typeof Headers, h instanceof Headers);
