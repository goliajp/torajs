// An empty Location resolves to the request's own URL, its query
// included (WHATWG URL parsing "" against a base gives the base
// without its fragment); the second request to it is answered. A
// Location of only a query keeps the path and replaces the query. A
// host whose runtime fetches only through a blocking client (linux)
// skips the requests. The expected output is node 26's (undici reads
// the Location "" as a URL, as the Fetch standard's location URL
// steps do); bun 1.4.4 answers the first 302 itself instead.
import http from "node:http";

let hits = 0;

const server = http.createServer((req, res) => {
  hits++;
  if (hits === 1) {
    res.statusCode = 302;
    res.setHeader("Location", "");
    res.end();
  } else if (hits === 3) {
    res.statusCode = 302;
    res.setHeader("Location", "?r=2");
    res.end();
  } else {
    res.end("at " + req.url);
  }
});

async function probe(port: number): Promise<void> {
  const base = "http://127.0.0.1:" + port;
  const a = await fetch(base + "/p/q?x=1");
  console.log(a.status, a.redirected, a.url === base + "/p/q?x=1", await a.text());
  const b = await fetch(base + "/p/q?x=1");
  console.log(b.status, b.redirected, b.url === base + "/p/q?r=2", await b.text());
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  server.listen(0, "127.0.0.1", () => {
    const addr: any = server.address();
    probe(addr.port).then(() => server.close());
  });
}
