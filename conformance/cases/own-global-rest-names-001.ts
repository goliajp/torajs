// The built-in classes a module's own classes shadow keep their names
// and their toStringTag.
class Headers {}
class Request {}
class URLPattern {}
class FormData {}
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
const made: [string, any, () => any][] = [
  ["Headers", (globalThis as any).Headers, () => new (globalThis as any).Headers()],
  ["Request", (globalThis as any).Request, () => new (globalThis as any).Request("http://a.test/")],
  ["URLPattern", (globalThis as any).URLPattern, () => new (globalThis as any).URLPattern({})],
  ["FormData", (globalThis as any).FormData, () => new (globalThis as any).FormData()],
];
for (const [n, G, make] of made) {
  console.log(n, typeof G, typeof G === "function" ? G.name : "-");
  attempt(n + " tag", () => {
    const v = make();
    return Object.prototype.toString.call(v) + " " + (v.constructor === G);
  });
}
console.log(Headers.name, Request.name, URLPattern.name, FormData.name);
