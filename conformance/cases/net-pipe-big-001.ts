import { createServer, connect, Socket } from "node:net";

// 4 MiB through a loopback echo: the server pipes each socket into
// itself, the client writes until write() answers false and waits for
// `drain`, and pauses its reading once for a while midway, which backs
// the echo up into the server's pipe. Every byte must come back once,
// in order.
const CHUNK = 64 * 1024;
const TOTAL = 4 * 1024 * 1024;

function byteAt(i: number): number {
  return (i * 7 + (i >> 11)) & 0xff;
}

const server = createServer();
server.on("connection", (sock: Socket) => {
  sock.pipe(sock);
  sock.on("close", () => {
    server.close();
  });
});

server.listen(0, "127.0.0.1", () => {
  const a = server.address();
  const client = connect(a === null ? 0 : a.port, "127.0.0.1");
  let sent = 0;
  let drains = 0;
  let waitedForDrain = false;
  const write = (): void => {
    while (sent < TOTAL) {
      const chunk = new Uint8Array(CHUNK);
      for (let i = 0; i < CHUNK; i++) chunk[i] = byteAt(sent + i);
      sent += CHUNK;
      if (!client.write(chunk)) {
        waitedForDrain = true;
        client.once("drain", () => {
          drains++;
          write();
        });
        return;
      }
    }
    client.end();
  };
  client.on("connect", write);

  let got = 0;
  let wrong = 0;
  let paused = false;
  client.on("data", (chunk: Buffer) => {
    for (let i = 0; i < chunk.length; i++) {
      if (chunk[i] !== byteAt(got + i)) wrong++;
    }
    got += chunk.length;
    if (!paused && got >= TOTAL / 4) {
      paused = true;
      client.pause();
      setTimeout(() => {
        console.log("resumed while paused " + client.isPaused());
        client.resume();
      }, 50);
    }
  });
  client.on("end", () => {
    console.log("echoed " + got + " of " + TOTAL + ", wrong " + wrong);
    console.log("waited for drain " + waitedForDrain + ", drains seen " + (drains > 0));
  });
  client.on("close", (hadError: boolean) => {
    console.log("client close " + hadError);
  });
});
