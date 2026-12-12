import { createServer, connect, Socket } from "node:net";

// n loopback connections opened and held idle (both ends in this
// process, so 2n descriptors), then closed; the reading is the peak RSS
const n = parseInt(process.argv[2], 10);

// connections started but not yet accepted are kept under the listen
// queue's length (kern.ipc.somaxconn is 128 on macOS): a connection
// that finds the queue full is reset
const WINDOW = 100;
let started = 0;
let port = 0;

const accepted: Socket[] = [];
const opened: Socket[] = [];
let up = 0;
let closed = 0;

function settle(): void {
  if (up < n || accepted.length < n) return;
  console.log(up, accepted.length);
  for (const s of opened) s.end();
}

function startMore(): void {
  while (started < n && started - accepted.length < WINDOW) {
    const k = started;
    started++;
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
}

const server = createServer();
server.on("connection", (s: Socket) => {
  accepted.push(s);
  s.on("close", () => {
    closed++;
    if (closed === n) server.close();
  });
  startMore();
  settle();
});

server.listen(0, "127.0.0.1", () => {
  port = server.address().port;
  startMore();
});
