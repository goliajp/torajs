// A program serves http and fetches from itself: the server answers
// while the fetch waits, as both run on the one event loop. A GET reads
// the status, a header and the body; a POST sends its body and a
// header, which the server echoes. A host whose runtime fetches only
// through a blocking client (linux) skips the requests.
import http from "node:http";

const server = http.createServer((req, res) => {
  let body = "";
  req.setEncoding("utf8");
  req.on("data", (chunk: string) => {
    body += chunk;
  });
  req.on("end", () => {
    res.setHeader("Content-Type", "text/plain");
    res.setHeader("X-Seen", String(req.headers["x-a"]));
    res.end(req.method + " " + req.url + " " + body);
  });
});

async function probe(port: number): Promise<void> {
  const base = "http://127.0.0.1:" + port;
  const g = await fetch(base + "/hello?x=1");
  console.log(g.status, g.headers.get("content-type"), g.url === base + "/hello?x=1");
  console.log(await g.text());
  const p = await fetch(base + "/submit", { method: "POST", body: "data", headers: { "X-A": "one" } });
  console.log(p.status, p.headers.get("x-seen"));
  console.log(await p.text());
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  server.listen(0, "127.0.0.1", () => {
    const addr: any = server.address();
    probe(addr.port).then(() => server.close());
  });
}
