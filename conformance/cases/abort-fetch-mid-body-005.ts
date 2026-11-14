// The readers of bytes of a body still arriving reject with the
// signal's reason once the signal aborts it, as text() does: the
// server sends the head and half of a body announced by its length,
// then stops. arrayBuffer() waiting when the abort comes rejects with
// the reason itself; arrayBuffer(), bytes() and blob() called after the
// abort reject with the default AbortError, and each read marks the
// body used. A host whose runtime fetches only through a blocking
// client (linux) skips the requests.
import http from "node:http";

const server = http.createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "text/plain", "Content-Length": "10" });
  res.write("hello");
});

async function probe(port: number): Promise<void> {
  const base = "http://127.0.0.1:" + port;
  const started = Date.now();

  const why = new Error("why");
  const ac = new AbortController();
  const r = await fetch(base + "/half", { signal: ac.signal });
  const reading = r.arrayBuffer();
  console.log("used while reading", r.bodyUsed);
  ac.abort(why);
  await reading.then(
    (b: any) => console.log("arrayBuffer", b.byteLength),
    (e: any) => console.log("arrayBuffer rejected with the reason itself", e === why),
  );

  for (const name of ["arrayBuffer", "bytes", "blob"]) {
    const bc = new AbortController();
    const s: any = await fetch(base + "/half", { signal: bc.signal });
    bc.abort();
    try {
      const v: any = await s[name]();
      console.log(name, "resolved", typeof v);
    } catch (e: any) {
      console.log(name, e.name, e instanceof DOMException, e.message);
    }
    console.log(name, "used", s.bodyUsed);
  }
  console.log("quick", Date.now() - started < 5000);
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  server.listen(0, "127.0.0.1", () => {
    const addr: any = server.address();
    probe(addr.port).then(() => server.close());
  });
}
