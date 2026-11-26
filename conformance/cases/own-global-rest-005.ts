// The injected Request keeps its headers in the built-in class, the one
// the global object holds, not in a module's own class of the name.
class Headers {
  mine = 1;
}
const G: any = (globalThis as any).Headers;
const r = new Request("http://a.test/", { headers: { a: "b" } });
console.log(typeof G, (r.headers as any) instanceof G, (r.headers as any).constructor === G, G === Headers);
console.log(r.headers.get("a"), (r.headers as any) instanceof Headers, new Headers().mine);
console.log(Object.prototype.toString.call(r.headers), r.headers.constructor.name);
