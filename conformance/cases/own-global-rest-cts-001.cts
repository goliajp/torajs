// A script's top-level class is no property of the global object
// (ECMA-262 16.1.7), which keeps the built-in class, and the injected
// Request keeps its headers in that class.
class Headers {
  mine = 1;
}
const G: any = (globalThis as any).Headers;
console.log(typeof G, G === Headers, new Headers().mine);
const r = new Request("http://a.test/", { headers: { a: "b" } });
console.log(r.headers.get("a"), (r.headers as any) instanceof Headers);
