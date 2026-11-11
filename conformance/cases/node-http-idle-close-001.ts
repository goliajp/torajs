// a connection that never sends a request is idle: server.close() ends
// it, the client sees the hang-up, and the process exits
import http from "node:http";

const server = http.createServer((req, res) => {
  console.log("request");
  res.end("x");
});
server.on("connection", () => console.log("connection"));

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  const req = http.request({ host: "127.0.0.1", port, method: "POST" });
  req.on("error", (e: any) => console.log("client error", e.code, e.message));
  req.on("close", () => console.log("client close"));
  server.on("connection", () => {
    server.close(() => console.log("server closed"));
  });
});
