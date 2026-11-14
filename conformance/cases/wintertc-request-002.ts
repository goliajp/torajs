// Request bodies (Fetch §5.2 "extract a body", §5.4): a string body sets
// Content-Type text/plain;charset=UTF-8 unless one is given, a buffer
// body is copied and sets none, a body is read once (bodyUsed, then a
// rejected TypeError), clone() of a used request is a TypeError, a GET
// or HEAD request with a body is a TypeError, and a request built from
// another takes its body and leaves it used; an init signal of null
// follows no signal, not the input request's. bun 1.4.4 differs: it
// sets no Content-Type for a string body, accepts a body on GET and
// HEAD, leaves the source request unused when another takes its body,
// accepts a used request as the input and a body moved to a GET, and
// answers the init's own signal (signal === ctl.signal is true); the
// expected output follows the standard.
function attempt(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e) {
    console.log(label, (e as Error).name, e instanceof TypeError);
  }
}
attempt("GET body", () => new Request("http://a/", { body: "x" }));
attempt("HEAD body", () => new Request("http://a/", { method: "HEAD", body: "x" }));
attempt("GET null body", () => new Request("http://a/", { body: null }));
const empty = new Request("http://a/");
empty.text().then((t) => console.log("empty", JSON.stringify(t), empty.bodyUsed));
async function main(): Promise<void> {
  const p = new Request("http://a/", { method: "POST", body: "héllo" });
  console.log(p.headers.get("content-type"), p.bodyUsed);
  console.log(await p.text(), p.bodyUsed);
  try {
    await p.text();
  } catch (e) {
    console.log("again", (e as Error).name);
  }
  attempt("clone used", () => p.clone());
  const typed = new Request("http://a/", { method: "POST", body: "x", headers: { "Content-Type": "text/x" } });
  console.log(typed.headers.get("content-type"));
  const q = new Request("http://a/", { method: "PUT", body: new Uint8Array([104, 105]) });
  console.log(q.headers.get("content-type"));
  const buf = await q.arrayBuffer();
  console.log(buf.byteLength, new Uint8Array(buf).join(","));
  const src = new Uint8Array([1, 2, 3]);
  const v = new Request("http://a/", { method: "POST", body: src.buffer });
  src[0] = 9;
  console.log((await v.bytes()).join(","));
  const c = new Request("http://a/", { method: "POST", body: '{"a":[1,2]}' });
  const c2 = c.clone();
  console.log((await c.json()).a.length, c.bodyUsed, c2.bodyUsed);
  const moved = new Request(c2, { method: "PATCH" });
  console.log(moved.method, c2.bodyUsed, moved.bodyUsed, await moved.text());
  attempt("from used", () => new Request(c2));
  attempt("from used with body", () => new Request(c2, { body: "new" }));
  attempt("to GET", () => new Request(new Request("http://a/", { method: "POST", body: "x" }), { method: "GET" }));
  const n = new Request("http://a/", { method: "POST", body: 42 as any });
  console.log(await n.text());
  const ctl = new AbortController();
  const withSignal = new Request("http://a/", { signal: ctl.signal });
  console.log(withSignal.signal === ctl.signal, withSignal.signal.aborted);
  const cl = withSignal.clone();
  ctl.abort("why");
  console.log(withSignal.signal.aborted, withSignal.signal.reason, cl.signal.aborted);
  attempt("bad signal", () => new Request("http://a/", { signal: {} as any }));
  const unfollowed = new Request(withSignal, { signal: null });
  console.log("null signal", unfollowed.signal.aborted, new Request(withSignal).signal.aborted);
}
main();
