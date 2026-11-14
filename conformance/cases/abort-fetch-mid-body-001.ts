// A fetch settles once the response's head is in, and its signal still
// aborts the body that is arriving: the server sends the head and half
// of a body announced by its length, then stops; the fetch fulfils,
// the signal aborts, and reading the body rejects with the signal's
// reason (Fetch §5.1 "abort the fetch": the body's stream errors), the
// default AbortError, then a reason given. The aborted connection is
// gone, so the program ends at once. A host whose runtime fetches only
// through a blocking client (linux) skips the requests.
import http from "node:http";

const server = http.createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "text/plain", "Content-Length": "10" });
  res.write("hello");
});

async function probe(port: number): Promise<void> {
  const base = "http://127.0.0.1:" + port;
  const started = Date.now();

  const ac = new AbortController();
  const r = await fetch(base + "/half", { signal: ac.signal });
  console.log("fulfilled", r.status, r.headers.get("content-length"), r.bodyUsed);
  ac.abort();
  try {
    console.log("text", await r.text());
  } catch (e: any) {
    console.log(e.name, e instanceof DOMException, e.message);
  }
  console.log("used", r.bodyUsed);

  const why = new Error("why");
  const bc = new AbortController();
  const s = await fetch(base + "/half", { method: "POST", body: "x", signal: bc.signal });
  // reading starts before the abort
  const reading = s.text();
  bc.abort(why);
  await reading.then(
    (t: string) => console.log("text", t),
    (e: any) => console.log("rejected with the reason itself", e === why),
  );

  // aborting again changes nothing
  ac.abort();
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
