import { createServer, connect, Socket } from "node:net";

// n loopback connections opened and held idle (both ends in this
// process, so 2n descriptors), then closed; the reading is the peak RSS
const n = parseInt(process.argv[2], 10);

const accepted: Socket[] = [];
const opened: Socket[] = [];
let up = 0;
let closed = 0;

function settle(): void {
  if (up < n || accepted.length < n) return;
  console.log(up, accepted.length);
  for (const s of opened) s.end();
}

const server = createServer();
server.on("connection", (s: Socket) => {
  accepted.push(s);
  s.on("close", () => {
    closed++;
    if (closed === n) server.close();
  });
  settle();
});

server.listen(0, "127.0.0.1", () => {
  const port: number = server.address().port;
  for (let k = 0; k < n; k++) {
    const c = connect(port, "127.0.0.1");
    c.on("connect", () => {
      up++;
      settle();
    });
    c.on("error", (err: any) => {
      console.log("connection", k, "failed:", err.code);
      process.exit(1);
    });
    opened.push(c);
  }
});
