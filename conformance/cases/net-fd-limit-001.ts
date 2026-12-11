// the soft limit on open descriptors is raised once the program has a
// socket: a child started after that inherits the raised limit, and 300
// loopback connections (600 descriptors) are held open at once
import { createServer, connect, Socket } from "node:net";
import { execSync } from "node:child_process";

const N = 300;
const WINDOW = 50;
const accepted: Socket[] = [];
const opened: Socket[] = [];
let started = 0;
let up = 0;
let closed = 0;
let port = 0;

function settle(): void {
  if (up < N || accepted.length < N) return;
  console.log(up, accepted.length);
  for (const s of opened) s.end();
}

function startMore(): void {
  while (started < N && started - accepted.length < WINDOW) {
    started++;
    const c = connect(port, "127.0.0.1");
    c.on("connect", () => {
      up++;
      settle();
    });
    opened.push(c);
  }
}

const server = createServer();
server.on("connection", (s: Socket) => {
  accepted.push(s);
  s.on("close", () => {
    closed++;
    if (closed === N) {
      server.close();
      console.log("closed", closed);
    }
  });
  startMore();
  settle();
});

server.listen(0, "127.0.0.1", () => {
  port = server.address().port;
  console.log(execSync("ulimit -n", { encoding: "utf8" }).trim());
  startMore();
});
