// 8 MiB written in 64 KiB pieces to a peer that reads, then rests 10 ms:
// write() answers false and `drain` follows; every byte arrives in order
import { createServer, connect, Socket } from "node:net";

const CHUNK = 64 * 1024;
const TOTAL = 8 * 1024 * 1024;

function byteAt(i: number): number {
  return (i * 7 + (i >> 11)) & 0xff;
}

function fold(h: number, b: number): number {
  return (h * 31 + b) % 1000000007;
}

const server = createServer();
server.on("connection", (s: Socket) => {
  let got = 0;
  let wrong = 0;
  let sum = 0;
  s.on("data", (chunk: Buffer) => {
    for (let i = 0; i < chunk.length; i++) {
      if (chunk[i] !== byteAt(got + i)) wrong++;
      sum = fold(sum, chunk[i]);
    }
    got += chunk.length;
    s.pause();
    setTimeout(() => {
      s.resume();
    }, 10);
  });
  s.on("end", () => {
    console.log("received " + got + " of " + TOTAL + ", wrong " + wrong + ", checksum " + sum);
  });
  s.on("close", () => {
    server.close();
  });
});

server.listen(0, "127.0.0.1", () => {
  const c = connect(server.address().port, "127.0.0.1");
  let sent = 0;
  let refusals = 0;
  let drains = 0;
  let sum = 0;
  const pump = (): void => {
    while (sent < TOTAL) {
      const chunk = new Uint8Array(CHUNK);
      for (let i = 0; i < CHUNK; i++) {
        chunk[i] = byteAt(sent + i);
        sum = fold(sum, chunk[i]);
      }
      sent += CHUNK;
      if (!c.write(chunk)) {
        refusals++;
        return;
      }
    }
    c.end();
  };
  c.on("drain", () => {
    drains++;
    pump();
  });
  c.on("connect", pump);
  c.on("close", (hadError: boolean) => {
    console.log("write answered false " + (refusals > 0) + ", drains " + (drains > 0) + ", every refusal drained " + (drains === refusals));
    console.log("sent checksum " + sum + ", client close " + hadError);
  });
});
