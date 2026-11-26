// A read of the global object's property beside a module's own class
// of the name, cast or direct, reads the built-in class.
class Headers {
  mine = 1;
}
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
const C: any = (globalThis as any).Headers;
const D: any = globalThis.Headers;
console.log(typeof C, C === Headers, C === D, new Headers().mine);
console.log(C.name, C.prototype.constructor === C);
attempt("made", () => {
  const v = new C([["a", "b"]]);
  return [v instanceof Headers, v instanceof C, Object.prototype.toString.call(v), v.constructor.name].join(" ");
});
attempt("used", () => {
  const v = new D([["a", "b"]]);
  return [v.get("a"), v.has("z")].join(" ");
});
