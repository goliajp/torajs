// a client that hangs up before its response takes the response with
// it: the response emits 'close' and then its request, a late end() is dropped without
// throwing, and the server goes on serving the next request
import http from "node:http";

let first: any = null;
let served = 0;
let port = 0;

const server = http.createServer((req, res) => {
  served++;
  console.log("request", req.url);
  req.on("close", () => console.log("req close", req.url));
  if (req.url === "/hang") {
    res.on("close", () => {
      console.log("res close, writableEnded", res.writableEnded);
      res.end("too late");
      console.log("end after close did not throw");
      next();
    });
    first.destroy();
    return;
  }
  res.end("ok " + served);
});

function next(): void {
  http.get({ host: "127.0.0.1", port, path: "/after" }, (res) => {
    let body = "";
    res.on("data", (c) => {
      body += c;
    });
    res.on("end", () => {
      console.log("second response", res.statusCode, body);
      server.close(() => console.log("server closed"));
    });
  });
}

server.listen(0, "127.0.0.1", () => {
  port = (server.address() as any).port;
  first = http.get({ host: "127.0.0.1", port, path: "/hang" }, () => {
    console.log("unexpected response");
  });
  first.on("error", (e: any) => console.log("client error", e.code, e.message));
  first.on("close", () => console.log("client close"));
});
