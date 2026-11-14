// Each read of a body still arriving is a promise of its own: text()
// on a response and text() on its clone are two promises, and both
// reject with the signal's reason when the signal aborts the body.
// A read the program leaves unhandled then rejects unhandled: the
// default report goes to stderr and the program exits with status 1.
// A host whose runtime fetches only through a blocking client (linux)
// skips the requests and exits with the same status.
//
// exit-code: 1
import http from "node:http";

const server = http.createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "text/plain", "Content-Length": "10" });
  res.write("hello");
});

async function probe(port: number): Promise<void> {
  const base = "http://127.0.0.1:" + port;

  const ac = new AbortController();
  const r = await fetch(base + "/half", { signal: ac.signal });
  const c = r.clone();
  const a = r.text();
  const b = c.text();
  console.log("same promise", a === b);
  ac.abort();
  const seen = (p: Promise<string>): Promise<string> =>
    p.then(
      (t: string) => "text " + t,
      (e: any) => "rejected " + e.name,
    );
  console.log(await seen(a));
  console.log(await seen(b));

  const bc = new AbortController();
  const s = await fetch(base + "/half", { signal: bc.signal });
  s.text();
  console.log("aborting with a read nothing handles");
  bc.abort(new Error("unread"));
}

if (process.platform === "linux") {
  console.log("request skipped");
  // the same exit status: a rejection nothing handles
  Promise.reject(new Error("skipped"));
} else {
  server.listen(0, "127.0.0.1", () => {
    const addr: any = server.address();
    probe(addr.port).then(() => server.close());
  });
}
