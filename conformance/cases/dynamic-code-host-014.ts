// A function cast to a class type still answers its own `constructor`:
// the cast changes no value, so the read reaches the Function constructor
// and calling it with a source string must throw an EvalError object
// (§19.2.1.2). bun compiles the string, so the expected output is written
// from the spec plus that refusal.
class Foo { x = 1; }
function f(): number { return 1; }
const C: any = (f as any as Foo).constructor;
try {
  const g = C("return 7");
  console.log("ran", typeof g === "function" ? g() : g);
} catch (e) {
  console.log(typeof e, e instanceof Error ? (e as Error).name + ": " + (e as Error).message : String(e));
}
