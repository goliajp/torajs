// %GeneratorFunction% (§27.3) read as a value: a generator function's
// `constructor` is the intrinsic, one identity on every read path, with
// the §27.3.2 / §27.3.3 properties and prototype chain.

function* g() {
  yield 1;
}
const gx: any = g;
const GF: any = Object.getPrototypeOf(g).constructor;

console.log("typeof:", typeof GF, typeof g.constructor, typeof gx.constructor);
console.log("identity:", g.constructor === GF, gx.constructor === GF);
console.log("genexpr:", (function* () {}).constructor === GF);
console.log("not Function:", GF !== Function);
console.log("name / length:", GF.name, GF.length);
console.log("prototype:", GF.prototype === Object.getPrototypeOf(g));
console.log("prototype.constructor:", GF.prototype.constructor === GF);
console.log("prototype.prototype:", GF.prototype.prototype === Object.getPrototypeOf(g.prototype));
console.log("[[Prototype]]:", Object.getPrototypeOf(GF) === Function);
console.log("prototype [[Prototype]]:", Object.getPrototypeOf(GF.prototype) === Function.prototype);
console.log("instanceof:", gx instanceof GF, GF instanceof Function);

const dp: any = Object.getOwnPropertyDescriptor(GF, "prototype");
console.log("GF.prototype:", dp.writable, dp.enumerable, dp.configurable);
const dn: any = Object.getOwnPropertyDescriptor(GF, "name");
console.log("GF.name:", dn.value, dn.writable, dn.enumerable, dn.configurable);
const dl: any = Object.getOwnPropertyDescriptor(GF, "length");
console.log("GF.length:", dl.value, dl.writable, dl.enumerable, dl.configurable);
const dc: any = Object.getOwnPropertyDescriptor(GF.prototype, "constructor");
console.log("GF.prototype.constructor:", dc.value === GF, dc.writable, dc.enumerable, dc.configurable);
const dpp: any = Object.getOwnPropertyDescriptor(GF.prototype, "prototype");
console.log("GF.prototype.prototype:", dpp.writable, dpp.enumerable, dpp.configurable);
console.log("toStringTag:", GF.prototype[Symbol.toStringTag]);
console.log("badge:", Object.prototype.toString.call(GF.prototype));
