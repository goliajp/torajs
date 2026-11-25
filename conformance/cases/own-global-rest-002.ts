// A read of the global object's property beside a module's own class
// of the name, cast or direct, reads the built-in class.
class Request {
  mine = 1;
}
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
const C: any = (globalThis as any).Request;
const D: any = globalThis.Request;
console.log(typeof C, C === Request, C === D, new Request().mine);
console.log(C.name, C.prototype.constructor === C);
attempt("made", () => {
  const v = new C("http://a.test/x", { method: "POST", headers: { a: "b" } });
  return [v instanceof Request, v instanceof C, Object.prototype.toString.call(v), v.constructor.name].join(" ");
});
attempt("used", () => {
  const v = new D("http://a.test/x", { method: "POST", headers: { a: "b" } });
  return [v.url, v.method, v.headers.get("a")].join(" ");
});
