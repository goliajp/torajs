// An annotated number[] slot can hold a function: an annotation does not
// convert the value it is given through `as any`. Reading `constructor`
// off it with a computed key reaches the Function constructor, so the
// call must throw an EvalError object (§20.2.1.1.1 step 16 reaches
// §19.2.1.2), never a bare string. bun compiles the string, so the
// expected output is written from the spec plus that refusal.
function f(): number { return 1; }
const k = ["con", "structor"].join("");
let r: number[] = (f as any);
const C: any = (r as any)[k];
try {
  const g = C("return 7");
  console.log("ran", typeof g === "function" ? g() : g);
} catch (e) {
  console.log(typeof e, e instanceof Error ? (e as Error).name + ": " + (e as Error).message : String(e));
}
