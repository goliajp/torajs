// a script's top-level class is no property of the global object
// (ECMA-262 16.1.7); bun wraps a .cts as CommonJS and is no oracle.
class DOMException {
  mine = 1;
}
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
const G: any = (globalThis as any).DOMException;
console.log(typeof G, G === DOMException, new DOMException().mine, typeof G === "function" ? G.name : "-");
attempt("made", () => {
  const v = new G("m", "AbortError");
  return [v instanceof G, v instanceof DOMException, v.code].join(" ");
});
