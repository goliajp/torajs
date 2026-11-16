// net-paused-exit-001.ts — the client pauses and ends its own side; the server
// writes, ends and closes its listener. Both directions finish while the client
// is still paused: the process exits with no data, end or close on the client
import { createServer, connect, Socket } from "node:net";
const t0 = Date.now();
const log = (s: string) => console.log((Date.now() - t0 < 1000 ? "early " : "late ") + s);
const server = createServer();
server.on("connection", (s: Socket) => { s.end("hello"); server.close(); s.on("close", () => log("server-side close")); });
server.listen(0, "127.0.0.1", () => {
  const c = connect(server.address().port, "127.0.0.1");
  c.pause();
  c.end();
  c.on("connect", () => log("connect"));
  c.on("data", (b: Buffer) => log("data " + b.length));
  c.on("end", () => log("end"));
  c.on("close", () => { log("close"); server.close(); });
  process.on("exit", () => log("exit"));
});
