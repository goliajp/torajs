// The built-in FormData is a multipart body; a module's own class of the
// name is an ordinary object, which a body converts to a string with the
// text/plain;charset=UTF-8 type (Fetch "extract a body").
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
const F: any = (globalThis as any).FormData;
attempt("platform", () => {
  const f = new F();
  f.append("a", "b");
  const r = new Request("http://a.test/", { method: "POST", body: f });
  return String(r.headers.get("content-type")).startsWith("multipart/form-data; boundary=");
});
const own = new Request("http://a.test/", { method: "POST", body: new FormData() as any });
console.log(own.headers.get("content-type"));
own.text().then((s) => console.log(s));
