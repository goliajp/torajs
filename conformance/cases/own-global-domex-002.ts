// what a built-in class throws is an instance of the global object's class
class DOMException {
  mine = 1;
}
function attempt(label: string, f: () => any): void {
  try {
    console.log(label, f());
  } catch (e: any) {
    console.log(label, "threw", e.name, e.message);
  }
}
const G: any = (globalThis as any).DOMException;
const c = new AbortController();
c.abort();
const r: any = c.signal.reason;
attempt("abort", () => [r instanceof G, r instanceof DOMException, r.constructor === G, r.constructor.name, r.name, r.code].join(" "));
attempt("static", () => {
  const s: any = AbortSignal.abort().reason;
  return [s instanceof G, s.name, Object.prototype.toString.call(s)].join(" ");
});
