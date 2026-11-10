// the Connection, Keep-Alive and Date fields http adds go on the wire
// but not into the headers getHeader() and getHeaders() read; a Host
// the client adds does
import http from "node:http";

const server = http.createServer((req, res) => {
  res.setHeader("X-A", "1");
  res.end("hi");
  console.log("server sees:", JSON.stringify(res.getHeaders()), res.getHeader("connection"), res.getHeader("date"));
  console.log("server has:", res.hasHeader("connection"), res.hasHeader("keep-alive"), res.hasHeader("date"));
  console.log("server names:", JSON.stringify(res.getHeaderNames()));
});

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  const req = http.request({ host: "127.0.0.1", port: port, path: "/" }, (res) => {
    const h = res.headers;
    console.log("on the wire:", typeof h.connection, typeof h.date, h["x-a"]);
    res.on("data", () => {});
    res.on("end", () => {
      console.log("client sees:", JSON.stringify(req.getHeaderNames()), req.getHeader("connection"));
      console.log("client host:", req.getHeader("host") === "127.0.0.1:" + port);
      server.close();
    });
  });
  req.end();
});
