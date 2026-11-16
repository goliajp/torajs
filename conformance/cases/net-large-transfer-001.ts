// one 1 MiB write over loopback: the peer counts every byte and folds
// them into an order-sensitive checksum, whatever the reads' sizes
import { createServer, connect, Socket } from "node:net";

const TOTAL = 1024 * 1024;

function byteAt(i: number): number {
  return (i * 13 + (i >> 9)) & 0xff;
}

function fold(h: number, b: number): number {
  return (h * 31 + b) % 1000000007;
}

let want = 0;
const data = new Uint8Array(TOTAL);
for (let i = 0; i < TOTAL; i++) {
  data[i] = byteAt(i);
  want = fold(want, data[i]);
}

const server = createServer();
server.on("connection", (s: Socket) => {
  let got = 0;
  let sum = 0;
  s.on("data", (chunk: Buffer) => {
    for (let i = 0; i < chunk.length; i++) sum = fold(sum, chunk[i]);
    got += chunk.length;
  });
  s.on("end", () => {
    console.log("received " + got + " checksum " + sum + " match " + (sum === want));
  });
  s.on("close", () => {
    server.close();
  });
});

server.listen(0, "127.0.0.1", () => {
  const c = connect(server.address().port, "127.0.0.1");
  c.on("connect", () => {
    c.write(data);
    c.end();
  });
  c.on("close", (hadError: boolean) => {
    console.log("client close " + hadError);
  });
});
