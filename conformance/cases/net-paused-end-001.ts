// net-paused-end-001.ts — the server writes and ends; the client pauses at once
// and resumes 50 ms later: data, end, close in that order, after the resume
import { createServer, connect, Socket } from "node:net";
const server = createServer();
server.on("connection", (s: Socket) => { s.end("hello"); });
server.listen(0, "127.0.0.1", () => {
  const c = connect(server.address().port, "127.0.0.1");
  const seen: string[] = [];
  c.pause();
  c.on("data", (b: Buffer) => { seen.push("data " + b.length); });
  c.on("end", () => { seen.push("end"); });
  c.on("close", () => { seen.push("close"); console.log(seen.join(", ")); server.close(); });
  setTimeout(() => { seen.push("resume"); c.resume(); }, 50);
});
