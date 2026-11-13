// A redirect keeps the request's Authorization within its origin and
// drops it on the way to another one: localhost and 127.0.0.1 are two
// origins although they reach the same server (Fetch §4.4, step 13).
// A 303 after a POST turns it into a GET that drops the body and the
// request-body headers but keeps the others. A host whose runtime
// fetches only through a blocking client (linux) skips the requests.
import http from "node:http";

let port = 0;

const server = http.createServer((req, res) => {
  const url = String(req.url);
  if (url === "/same") {
    res.statusCode = 302;
    res.setHeader("Location", "/seen");
    res.end();
  } else if (url === "/cross") {
    res.statusCode = 302;
    res.setHeader("Location", "http://localhost:" + port + "/seen");
    res.end();
  } else if (url === "/other") {
    res.statusCode = 303;
    res.setHeader("Location", "/seen");
    res.end();
  } else {
    const h = req.headers;
    res.end(
      [req.method, h["host"] === "localhost:" + port ? "localhost" : "127.0.0.1",
       String(h["authorization"]), String(h["content-type"]),
       String(h["content-language"]), String(h["x-keep"])].join(" "),
    );
  }
});

async function probe(): Promise<void> {
  const base = "http://127.0.0.1:" + port;
  const auth = { Authorization: "Bearer t" };
  const same = await fetch(base + "/same", { headers: auth });
  console.log(same.redirected, await same.text());
  const cross = await fetch(base + "/cross", { headers: auth });
  console.log(cross.redirected, cross.url === "http://localhost:" + port + "/seen");
  console.log(await cross.text());
  const other = await fetch(base + "/other", {
    method: "POST",
    body: "data",
    headers: { "Content-Type": "text/plain", "Content-Language": "en", "X-Keep": "k" },
  });
  console.log(other.redirected, await other.text());
}

if (process.platform === "linux") {
  console.log("request skipped");
} else {
  server.listen(0, "127.0.0.1", () => {
    const addr: any = server.address();
    port = addr.port;
    probe().then(() => server.close());
  });
}
