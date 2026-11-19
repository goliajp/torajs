// Reflect.get with the literal key reads `constructor` off a function
// (§28.1.5): the answer is the Function constructor, so calling it with a
// source string must throw an EvalError object (§19.2.1.2). bun compiles
// the string, so the expected output is written from the spec plus that
// refusal.
function f(): number { return 1; }
const C: any = Reflect.get(f, "constructor");
try {
  const g = C("return 7");
  console.log("ran", typeof g === "function" ? g() : g);
} catch (e) {
  console.log(typeof e, e instanceof Error ? (e as Error).name + ": " + (e as Error).message : String(e));
}
