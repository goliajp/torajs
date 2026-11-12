// The three function-kind constructors as values: the computed
// `f["constructor"]` read answers the same identity as the dotted one,
// Function.prototype.toString prints each in the §20.2.3.5 native form
// under its initial name, and calling or constructing one (dynamic code,
// §20.2.1.1.1 CreateDynamicFunction) reaches HostEnsureCanCompileStrings
// (§19.2.1.2), which in a program that carries no compiler refuses the
// source with the EvalError a call of `Function` through a value raises.
// bun compiles the source, so the expected output is written from the
// spec plus that refusal.

function* g() {
  yield 1;
}
async function af() {
  return 1;
}
async function* ag() {
  yield 1;
}
const GF: any = Object.getPrototypeOf(g).constructor;
const AF: any = Object.getPrototypeOf(af).constructor;
const AGF: any = Object.getPrototypeOf(ag).constructor;
const gx: any = g;
const key = "constructor";

console.log("computed:", g["constructor"] === GF, af["constructor"] === AF, ag["constructor"] === AGF);
console.log("computed any:", gx["constructor"] === GF, gx[key] === GF);
console.log("toString:", Function.prototype.toString.call(GF));
console.log("toString:", Function.prototype.toString.call(AF));
console.log("toString:", Function.prototype.toString.call(AGF));

function probe(label: string, run: () => unknown): void {
  try {
    run();
    console.log(label, "returned");
  } catch (e) {
    console.log(label, e instanceof EvalError);
  }
}
const F: any = Function;
probe("Function():", () => F("return 1"));
probe("GF():", () => GF("yield 1"));
probe("new GF():", () => new GF("yield 1"));
probe("AF():", () => AF("return 1"));
probe("new AF():", () => new AF("return 1"));
probe("AGF():", () => AGF("yield 1"));
probe("new AGF():", () => new AGF("yield 1"));
