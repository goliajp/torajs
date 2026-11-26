// A read of the global object's property beside a module's own class
// of the name, cast or direct, reads the built-in class.
class URLPattern {
  mine = 1;
}
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
const C: any = (globalThis as any).URLPattern;
const D: any = globalThis.URLPattern;
console.log(typeof C, C === URLPattern, C === D, new URLPattern().mine);
console.log(C.name, C.prototype.constructor === C);
attempt("made", () => {
  const v = new C({ pathname: "/:id" });
  return [v instanceof URLPattern, v instanceof C, Object.prototype.toString.call(v), v.constructor.name].join(" ");
});
attempt("used", () => {
  const v = new D({ pathname: "/:id" });
  return [v.pathname, v.test("http://a.test/5"), v.exec("http://a.test/5").pathname.groups.id].join(" ");
});
