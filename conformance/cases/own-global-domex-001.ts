// a module declaring its own DOMException keeps it; the global object
// still holds the built-in class, read through a cast or directly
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
console.log(typeof G, G === DOMException, new DOMException().mine);
console.log(typeof G === "function" ? G.name : "-", typeof G === "function" && G.prototype.constructor === G);
attempt("made", () => {
  const v = new G("m", "AbortError");
  return [v instanceof DOMException, v instanceof G, v instanceof Error, Object.prototype.toString.call(v), v.constructor === G, v.constructor.name, v.name, v.message, v.code].join(" ");
});
attempt("consts", () => [G.ABORT_ERR, G.prototype.DATA_CLONE_ERR, new G().name, String(new G("m", "TimeoutError"))].join(" "));
const H: any = globalThis.DOMException;
console.log(H === G);
console.log(typeof H, H === DOMException, new DOMException().mine);
console.log(typeof H === "function" ? H.name : "-", typeof H === "function" && H.prototype.constructor === H);
attempt("made", () => {
  const v = new H("m", "AbortError");
  return [v instanceof DOMException, v instanceof H, v instanceof Error, Object.prototype.toString.call(v), v.constructor === H, v.constructor.name, v.name, v.message, v.code].join(" ");
});
attempt("consts", () => [H.ABORT_ERR, H.prototype.DATA_CLONE_ERR, new H().name, String(new H("m", "TimeoutError"))].join(" "));
