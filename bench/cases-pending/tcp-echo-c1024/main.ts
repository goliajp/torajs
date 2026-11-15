import { createServer, connect, Socket } from "node:net";

// c loopback connections, each sending `rounds` messages of `size` bytes
// and waiting for each to come back whole before the next; the server
// and the clients on the same event loop
const c = parseInt(process.argv[2], 10);
const rounds = parseInt(process.argv[3], 10);
const size = parseInt(process.argv[4], 10);

const server = createServer();
server.on("connection", (s: Socket) => {
  s.on("data", (chunk: Buffer) => {
    s.write(chunk);
  });
});

let open = c;
let echoed = 0;
let sum = 0;

function client(port: number, k: number): void {
  let msg = "";
  for (let i = 0; i < size; i++) msg += String.fromCharCode(97 + ((i + k) % 26));
  let left = rounds;
  let pending = 0;
  const sock = connect(port, "127.0.0.1");
  sock.on("connect", () => {
    pending = size;
    sock.write(msg);
  });
  sock.on("data", (chunk: Buffer) => {
    for (let i = 0; i < chunk.length; i++) sum = (sum + chunk[i] * (k + 1)) % 1000000007;
    echoed += chunk.length;
    pending -= chunk.length;
    if (pending > 0) return;
    left--;
    if (left > 0) {
      pending = size;
      sock.write(msg);
    } else {
      sock.end();
    }
  });
  sock.on("close", () => {
    open--;
    if (open === 0) {
      console.log(c * rounds, echoed, sum);
      server.close();
    }
  });
}

server.listen(0, "127.0.0.1", () => {
  const port: number = server.address().port;
  for (let k = 0; k < c; k++) client(port, k);
});
