// A timer aborts a body the program is waiting on: the server sends the
// head and a first chunk of a chunked body and never ends it; the read
// that is waiting rejects with the signal's reason when the timer
// fires. A second response whose body is aborted and never read raises
// nothing. Neither connection keeps the program alive afterwards. A
// host whose runtime fetches only through a blocking client (linux)
// skips the requests.
import http from "node:http";

const server = http.createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "text/plain" });
  res.write("first ");
});

async function probe(port: number): Promise<void> {
  const base = "http://127.0.0.1:" + port;
  const started = Date.now();
  const ac = new AbortController();
  const r = await fetch(base + "/open", { signal: ac.signal });
  console.log("fulfilled", r.status, r.headers.get("transfer-encoding"));
  setTimeout(() => ac.abort(), 50);
  await r.text().then(
    (t: string) => console.log("text", t),
    (e: any) => console.log("rejected", e.name, e.message),
  );

  const bc = new AbortController();
  const s = await fetch(base + "/open", { signal: bc.signal });
  bc.abort(new Error("unread"));
  console.log("unread", s.status, s.bodyUsed);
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
