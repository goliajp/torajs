// a class extending the built-in DOMException read off the global object, beside the module's own class of the name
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
console.log(new DOMException().mine);
attempt("extends", () => {
  class E extends (globalThis as any).DOMException {}
  const e: any = new E("m", "AbortError");
  return [e instanceof E, e instanceof DOMException, e instanceof Error, e.name, e.message, e.code, Object.prototype.toString.call(e), E.name].join(" ");
});
