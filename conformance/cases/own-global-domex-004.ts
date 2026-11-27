// a class extending the injected DOMException read off the global object
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
attempt("extends", () => {
  class E extends (globalThis as any).DOMException {}
  const e: any = new E("m", "AbortError");
  return [e instanceof E, e instanceof Error, e.name, e.message, e.code, Object.prototype.toString.call(e), E.name].join(" ");
});
