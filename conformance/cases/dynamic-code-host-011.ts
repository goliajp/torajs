// The same as dynamic-code-host-010, with the computed read made straight
// on the annotated identifier: the receiver's annotation must not be what
// decides whether the program can reach the Function constructor.
function f(): number { return 1; }
const k = ["con", "structor"].join("");
let r: number[] = (f as any);
try {
  const C: any = r[k as any];
  const g = C("return 7");
  console.log("ran", typeof g === "function" ? g() : g);
} catch (e) {
  console.log(typeof e, e instanceof Error ? (e as Error).name + ": " + (e as Error).message : String(e));
}
