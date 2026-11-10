// %AsyncFunction% (§27.7) and %AsyncGeneratorFunction% (§27.4) read as
// values: each kind's `constructor`, its prototype object, and the
// links between them and %Function%.

async function af() {
  return 1;
}
async function* ag() {
  yield 1;
}
const ax: any = af;
const agx: any = ag;
const AF: any = Object.getPrototypeOf(af).constructor;
const AGF: any = Object.getPrototypeOf(ag).constructor;
const GF: any = Object.getPrototypeOf(function* () {}).constructor;

console.log("typeof:", typeof AF, typeof AGF);
console.log("names:", AF.name, AGF.name, AF.length, AGF.length);
console.log("identity:", af.constructor === AF, ax.constructor === AF);
console.log("identity async gen:", ag.constructor === AGF, agx.constructor === AGF);
console.log("expr forms:", (async function () {}).constructor === AF, (async function* () {}).constructor === AGF);
console.log("distinct:", AF !== Function, AGF !== GF, AGF !== AF);
console.log("AF.prototype:", AF.prototype === Object.getPrototypeOf(af), AF.prototype !== Function.prototype);
console.log("AGF.prototype:", AGF.prototype === Object.getPrototypeOf(ag));
console.log("back links:", AF.prototype.constructor === AF, AGF.prototype.constructor === AGF);
console.log("AGF.prototype.prototype:", AGF.prototype.prototype === Object.getPrototypeOf(ag.prototype));
console.log("[[Prototype]]:", Object.getPrototypeOf(AF) === Function, Object.getPrototypeOf(AGF) === Function);
console.log(
  "prototype [[Prototype]]:",
  Object.getPrototypeOf(AF.prototype) === Function.prototype,
  Object.getPrototypeOf(AGF.prototype) === Function.prototype
);
console.log("instanceof:", ax instanceof AF, agx instanceof AGF, AF instanceof Function);
const dp: any = Object.getOwnPropertyDescriptor(AF, "prototype");
console.log("AF.prototype desc:", dp.writable, dp.enumerable, dp.configurable);
const dc: any = Object.getOwnPropertyDescriptor(AF.prototype, "constructor");
console.log("AF.prototype.constructor desc:", dc.value === AF, dc.writable, dc.enumerable, dc.configurable);
console.log("toStringTag:", AF.prototype[Symbol.toStringTag], AGF.prototype[Symbol.toStringTag]);
