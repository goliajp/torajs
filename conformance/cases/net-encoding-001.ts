import { createServer, connect, Socket } from "node:net";

// a socket with an encoding decodes as a StringDecoder: a character or a
// base64 group split between two writes (sent apart, so they arrive as
// separate reads) is decoded once whole, and what is left at the end is
// flushed before `end`. The joined text does not depend on how the
// bytes were cut.
const plans: number[][][] = [
  [[1, 2, 3, 4], [5, 6], [7]],
  [[0x61, 0xc3], [0xa9, 0x62], [0xe2, 0x82]],
  [[0x61], [0x00, 0x3d], [0xd8, 0x00], [0xde]],
];
const encodings = ["base64", "utf8", "utf16le"];
let served = 0;

const server = createServer();
server.on("connection", (sock: Socket) => {
  const plan = plans[served++];
  let i = 0;
  const next = (): void => {
    if (i === plan.length) {
      sock.end();
      return;
    }
    sock.write(new Uint8Array(plan[i++]));
    setTimeout(next, 20);
  };
  next();
});

function run(k: number, port: number): void {
  if (k === plans.length) {
    server.close();
    return;
  }
  const client = connect(port, "127.0.0.1");
  client.setEncoding(encodings[k]);
  const parts: string[] = [];
  client.on("data", (s: string) => {
    parts.push(s);
  });
  client.on("end", () => {
    console.log(encodings[k] + " " + JSON.stringify(parts.join("")));
  });
  client.on("close", () => {
    run(k + 1, port);
  });
}

server.listen(0, "127.0.0.1", () => {
  const a = server.address();
  run(0, a === null ? 0 : a.port);
});
