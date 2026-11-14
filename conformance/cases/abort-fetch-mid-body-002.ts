// A fetch with a signal that is never aborted reads a body sent in
// parts: the fetch fulfils on the head, before the server sends the
// rest, and the body reads whole once its last chunk is in, through
// text() and json(). Aborting the signal after the body is whole
// changes nothing. A host whose runtime fetches only through a
// blocking client (linux) skips the requests.
import http from "node:http";

const events: string[] = [];

const server = http.createServer((req, res) => {
  res.writeHead(200, { "Content-Type": "application/json" });
  res.write('{"parts":');
  setTimeout(() => {
    events.push("server sends the rest");
    res.write('["a",');
    setTimeout(() => res.end('"b"]}'), 30);
  }, 100);
});

async function probe(port: number): Promise<void> {
  const base = "http://127.0.0.1:" + port;
  const ac = new AbortController();
  const r = await fetch(base + "/parts", { signal: ac.signal });
  events.push("fulfilled " + r.status);
  const t = await r.text();
  events.push("text " + t);
  console.log(events.join("\n"));
  ac.abort();
  console.log("used", r.bodyUsed);

  const j = await fetch(base + "/parts", { signal: ac.signal }).then(
    (x: any) => "fulfilled",
    (e: any) => "rejected " + e.name,
  );
  console.log(j);

  const bc = new AbortController();
  const s = await fetch(base + "/parts", { signal: bc.signal });
  const v: any = await s.json();
  console.log(JSON.stringify(v));
  bc.abort();
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  server.listen(0, "127.0.0.1", () => {
    const addr: any = server.address();
    probe(addr.port).then(() => server.close());
  });
}
