import { createServer, connect, Socket } from "node:net";

// n round trips of one byte over one loopback connection, the server
// and the client on the same event loop
const n = parseInt(process.argv[2], 10);

const server = createServer();
server.on("connection", (s: Socket) => {
  s.on("data", (chunk: Buffer) => {
    s.write(chunk);
  });
});

server.listen(0, "127.0.0.1", () => {
  const port: number = server.address().port;
  let left = n;
  let sum = 0;
  let trips = 0;
  const c = connect(port, "127.0.0.1");
  c.on("connect", () => {
    c.write("x");
  });
  c.on("data", (chunk: Buffer) => {
    for (let i = 0; i < chunk.length; i++) sum += chunk[i] + (trips & 7);
    trips++;
    left--;
    if (left > 0) {
      c.write(left % 2 === 0 ? "x" : "y");
    } else {
      console.log(trips, sum);
      c.end();
    }
  });
  c.on("close", () => {
    server.close();
  });
});
