// Destructuring takes `constructor` off a function the way a member read
// does: the binding is the Function constructor (§20.2.3.4 through the
// prototype chain), so calling it with a source string must throw an
// EvalError object (§20.2.1.1.1 step 16 reaches §19.2.1.2). bun compiles
// the string, so the expected output is written from the spec plus that
// refusal.
function f(): number { return 1; }
const { constructor: C } = f as any;
try {
  const g = C("return 7");
  console.log("ran", typeof g === "function" ? g() : g);
} catch (e) {
  console.log(typeof e, e instanceof Error ? (e as Error).name + ": " + (e as Error).message : String(e));
}
