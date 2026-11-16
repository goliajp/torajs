// every 1 ms a 1-byte write with a numbered callback, behind an 8 MiB write
// the peer drains as it arrives; callbacks must come in write order
import { createServer, connect, Socket } from "node:net";
const server = createServer();
const got: number[] = [];
server.on("connection", (s: Socket) => { s.on("data", () => {}); s.on("end", () => { s.end(); server.close(); }); });
server.listen(0, "127.0.0.1", () => {
  const c = connect(server.address().port, "127.0.0.1");
  c.on("connect", () => {
    c.write(new Uint8Array(8 * 1024 * 1024), () => { got.push(0); });
    let k = 1;
    const t = setInterval(() => {
      const n = k++;
      c.write("x", () => { got.push(n); });
      if (n === 200) { clearInterval(t); c.end(); }
    }, 1);
  });
  c.on("close", () => {
    let ok = true;
    for (let i = 0; i < got.length; i++) if (got[i] !== i) ok = false;
    console.log("callbacks", got.length, "in order", ok);
  });
});
