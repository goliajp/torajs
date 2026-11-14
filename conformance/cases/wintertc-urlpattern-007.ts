// URLPattern as a program uses it: a route table matched against request
// URLs, a match's groups read by name, test() with a base URL, the class
// on the global object, its string tag, and a pattern refused by
// structuredClone.
// bun 1.4.4 lays a result out as inputs, protocol, ..., hash and each
// component as input, groups; the standard converts both dictionaries
// with their members in lexicographic order (hash, hostname, inputs, ...;
// groups, input), which the two Object.keys lines here expect.
const book = new URLPattern({ pathname: "/books/:id" });
const m = book.exec("https://example.com/books/42");
console.log(m === null ? "none" : m.pathname.groups.id);
console.log(book.test("https://example.com/books/"), book.test({ pathname: "/books/7" }));
console.log(book.test("/books/9", "https://example.com"), book.test("/books/9", "not a url"));

const routes: URLPattern[] = [
  new URLPattern("/users/:user/posts/:post(\\d+)", "https://api.example.com"),
  new URLPattern({ hostname: "{*.}?example.com", pathname: "/static/*" }),
  new URLPattern("http{s}?://:host.example.org/:rest*"),
];
const urls = [
  "https://api.example.com/users/ana/posts/9",
  "https://api.example.com/users/ana/posts/nine",
  "https://cdn.example.com/static/css/site.css",
  "http://docs.example.org/a/b/c",
  "https://other.org/",
];
for (const u of urls) {
  let found = "no route";
  for (let i = 0; i < routes.length; i++) {
    const r = routes[i].exec(u);
    if (r !== null) {
      const g: any = i === 1 ? r.pathname.groups : i === 0 ? r.pathname.groups : r.hostname.groups;
      found = "route " + i + " " + JSON.stringify(g) + (i === 2 ? " " + JSON.stringify(r.pathname.groups) : "");
      break;
    }
  }
  console.log(u, "->", found);
}
console.log(routes.map((r) => r.hasRegExpGroups).join(","));
console.log(routes[0].protocol, routes[0].hostname, routes[0].pathname, routes[2].protocol, routes[2].hostname);

console.log(typeof URLPattern, typeof globalThis.URLPattern, book instanceof URLPattern);
console.log(Object.prototype.toString.call(book));
const any: any = book.exec({ pathname: "/books/1" });
console.log(Object.keys(any).join(","));
console.log(Object.keys(any.pathname).join(","));
try {
  structuredClone(book);
  console.log("cloned");
} catch (e: any) {
  console.log(e.name);
}
try {
  new URLPattern({ pathname: "/:id/:id" });
} catch (e) {
  console.log(e instanceof TypeError);
}
