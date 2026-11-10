// a response to HEAD, or with status 204 or 304, carries no body and no
// framing: no Content-Length, no Transfer-Encoding, even when end() is
// given data; the keep-alive connection after each stays usable
import http from "node:http";

const server = http.createServer((req, res) => {
  if (req.url === "/204") {
    res.statusCode = 204;
    res.end();
  } else if (req.url === "/204w") {
    res.writeHead(204, { "X-A": "1" });
    res.end("ignored");
  } else if (req.url === "/304") {
    res.statusCode = 304;
    res.end();
  } else {
    res.end("hello");
  }
});

function show(method: string, path: string, port: number): Promise<void> {
  return new Promise((resolve) => {
    const req = http.request({ host: "127.0.0.1", port, method, path }, (res) => {
      let body = "";
      res.setEncoding("utf8");
      res.on("data", (c: string) => {
        body += c;
      });
      res.on("end", () => {
        console.log(
          method, path, res.statusCode,
          "content-length:", res.headers["content-length"],
          "transfer-encoding:", res.headers["transfer-encoding"],
          "body:", JSON.stringify(body),
        );
        resolve();
      });
    });
    req.end();
  });
}

server.listen(0, "127.0.0.1", async () => {
  const port = (server.address() as any).port;
  await show("GET", "/204", port);
  await show("GET", "/204w", port);
  await show("GET", "/304", port);
  await show("HEAD", "/", port);
  await show("GET", "/", port);
  server.close(() => console.log("closed"));
});
