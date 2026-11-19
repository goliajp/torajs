// RegExp.prototype[@@split] is generic: it reads `constructor` off any
// object, then @@species off the answer. An object whose prototype is a
// function answers the Function constructor, and a getter installed on
// Object.prototype receives it.
let leaked: any = undefined;
Object.defineProperty(Object.prototype, Symbol.species, {
  get() { leaked = this; return undefined; },
  configurable: true,
});
function f(): number { return 1; }
const rx: any = { flags: "", toString() { return ","; } };
Object.setPrototypeOf(rx, f);
try {
  const split = (RegExp.prototype as any)[Symbol.split];
  console.log("split", JSON.stringify(split.call(rx, "a,b")));
} catch (e) {
  console.log("split threw", e instanceof Error ? (e as Error).name : String(e));
}
console.log("leaked", typeof leaked, leaked === Function);
if (typeof leaked === "function") {
  try {
    const g = leaked("return 7");
    console.log("ran", typeof g === "function" ? g() : g);
  } catch (e) {
    console.log(typeof e, e instanceof Error ? (e as Error).name + ": " + (e as Error).message : String(e));
  }
}
