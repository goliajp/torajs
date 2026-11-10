import http from "node:http";

const server = http.createServer((req, res) => {
  console.log("server:", req.method, req.url, req.headers.connection);
  if (req.url === "/chunked") {
    res.writeHead(200, { "Content-Type": "text/plain" });
    res.write("part one, ");
    res.end("part two");
  } else {
    res.end("whole");
  }
});

function fetchOne(port: number, path: string, headers: Record<string, string>, done: () => void): void {
  http.get({ host: "127.0.0.1", port: port, path: path, headers: headers }, (res) => {
    let text = "";
    res.setEncoding("utf8");
    res.on("data", (chunk: string) => {
      text += chunk;
    });
    res.on("end", () => {
      console.log("client:", path, res.statusCode, res.headers.connection);
      console.log("  content-length:", res.headers["content-length"]);
      console.log("  transfer-encoding:", res.headers["transfer-encoding"]);
      console.log("  body:", JSON.stringify(text));
      done();
    });
  });
}

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  fetchOne(port, "/whole", { Connection: "keep-alive" }, () => {
    fetchOne(port, "/chunked", { Connection: "keep-alive" }, () => {
      fetchOne(port, "/close", { Connection: "close" }, () => {
        server.close(() => {
          console.log("closed");
        });
      });
    });
  });
});
