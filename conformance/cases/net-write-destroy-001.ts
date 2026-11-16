// a write the socket took at once, then destroy before the next tick:
// its callback still gets null, as the bytes are already with the kernel
import { createServer, connect, Socket } from "node:net";
const server = createServer();
server.on("connection", (s: Socket) => { s.on("data", () => {}); s.on("close", () => { server.close(); }); s.on("error", () => {}); });
server.listen(0, "127.0.0.1", () => {
  const c = connect(server.address().port, "127.0.0.1");
  c.on("connect", () => {
    c.write("hi", (e?: any) => { console.log("cb", e === null ? "null" : e === undefined ? "undefined" : e.code); });
    c.destroy();
  });
  c.on("close", () => { console.log("close"); });
});
