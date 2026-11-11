// the module object carries globalAgent, OutgoingMessage and
// setMaxIdleHTTPParsers, read at the top level and inside a function;
// flushHeaders() sends the head before any body, so the body is chunked
import http from "node:http";
import { globalAgent, OutgoingMessage } from "node:http";

function members(): string {
  return [
    http.globalAgent === globalAgent,
    http.globalAgent instanceof http.Agent,
    http.OutgoingMessage === OutgoingMessage,
    typeof http.setMaxIdleHTTPParsers,
  ].join(" ");
}
console.log("top:", typeof http.globalAgent, typeof http.OutgoingMessage);
console.log("in a function:", members());

const server = http.createServer((req, res) => {
  res.flushHeaders();
  console.log("headersSent after flushHeaders:", res.headersSent);
  res.end("ok");
});

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  http.get({ host: "127.0.0.1", port, path: "/" }, (res) => {
    let body = "";
    res.on("data", (c) => {
      body += c;
    });
    res.on("end", () => {
      console.log("client:", res.statusCode, res.headers["transfer-encoding"], body);
      server.close();
    });
  });
});
