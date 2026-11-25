
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
attempt("domex-global", () => {
  class E extends (globalThis as any).DOMException {}
  console.log("defined", typeof E);
  const e: any = new E("m", "AbortError");
  console.log("constructed");
  return [e instanceof E, e.constructor === E, Object.prototype.toString.call(e), E.name].join(" ");
});
