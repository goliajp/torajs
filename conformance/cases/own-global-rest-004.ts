// A read of the global object's property beside a module's own class
// of the name, cast or direct, reads the built-in class.
class FormData {
  mine = 1;
}
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
const C: any = (globalThis as any).FormData;
const D: any = globalThis.FormData;
console.log(typeof C, C === FormData, C === D, new FormData().mine);
console.log(C.name, C.prototype.constructor === C);
attempt("made", () => {
  const v = new C();
  return [v instanceof FormData, v instanceof C, Object.prototype.toString.call(v), v.constructor.name].join(" ");
});
attempt("used", () => {
  const v = new D();
  return [(v.append("a", "b"), v.get("a")), v.has("z"), [...v.keys()].join()].join(" ");
});
