// The injected Response keeps its headers in the built-in class, not in a
// module's own class of the name.
class Headers {
  mine = 1;
}
const r = new Response("x", { status: 201, headers: { a: "b" } });
console.log(r.status, r.headers.get("a"), (r.headers as any) instanceof Headers, new Headers().mine);
console.log(Object.prototype.toString.call(r.headers), r.headers.constructor.name);
