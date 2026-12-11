// the global Proxy constructor read as a value: identity, shape, construct and call
const P: any = Proxy;
function id(x: any): any {
  return x;
}
console.log(typeof P);
console.log(P === Proxy, id(Proxy) === P);
console.log(Object.getPrototypeOf(P) === Function.prototype);
console.log(Object.prototype.hasOwnProperty.call(P, "prototype"), P.prototype);
console.log(JSON.stringify(Object.getOwnPropertyNames(P)));
const dl: any = Object.getOwnPropertyDescriptor(P, "length");
console.log(dl.value, dl.writable, dl.enumerable, dl.configurable);
const dn: any = Object.getOwnPropertyDescriptor(P, "name");
console.log(dn.value, dn.writable, dn.enumerable, dn.configurable);
const dr: any = Object.getOwnPropertyDescriptor(P, "revocable");
console.log(typeof dr.value, dr.writable, dr.enumerable, dr.configurable);
console.log(Object.isExtensible(P), Object.prototype.toString.call(P));
const p: any = new P({ a: 1 }, {});
console.log(p.a);
const q: any = Reflect.construct(P, [{ b: 2 }, {}]);
console.log(q.b);
try {
  P({}, {});
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  new P(1, {});
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
const xs: any[] = [Proxy];
console.log(xs[0] === P);
