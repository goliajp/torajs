// %Function.prototype% taken with Object.getPrototypeOf, then read with a
// key computed at run time: the key spells `constructor`, so the answer
// is the Function constructor and calling it with a source string must
// throw an EvalError object (§19.2.1.2). bun compiles the string, so the
// expected output is written from the spec plus that refusal.
function f(): number { return 1; }
const k = ["con", "structor"].join("");
const P: any = Object.getPrototypeOf(f);
const C: any = P[k];
try {
  const g = C("return 7");
  console.log("ran", typeof g === "function" ? g() : g);
} catch (e) {
  console.log(typeof e, e instanceof Error ? (e as Error).name + ": " + (e as Error).message : String(e));
}
