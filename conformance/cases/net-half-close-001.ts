import { createServer, connect, Socket } from "node:net";

// the client ends its side first; the server answers only after it saw
// that end, so the answer arrives on a socket that has already ended
const log: string[] = [];
let closes = 0;
let clientHadError = "";

// the two closes may come in either order; print once both happened
function closed(): void {
  closes++;
  if (closes < 2) return;
  for (const line of log) console.log(line);
  console.log("client close " + clientHadError + ", server closed");
}

const server = createServer({ allowHalfOpen: true });
server.on("connection", (sock: Socket) => {
  let got = "";
  sock.setEncoding("utf8");
  sock.on("data", (chunk: string) => {
    got += chunk;
  });
  sock.on("end", () => {
    log.push("server saw end after " + JSON.stringify(got));
    setTimeout(() => {
      sock.end("reply to " + got);
    }, 20);
  });
  sock.on("close", () => {
    server.close();
  });
});

server.listen(0, "127.0.0.1", () => {
  const client = connect(server.address().port, "127.0.0.1");
  client.on("connect", () => {
    client.write("hello");
    client.end();
  });
  let answer = "";
  client.on("finish", () => {
    log.push("client finished writing, writable " + client.writable);
  });
  client.on("data", (chunk: Buffer) => {
    answer += chunk.toString("utf8");
  });
  client.on("end", () => {
    log.push("client got " + JSON.stringify(answer) + " after its own end");
  });
  client.on("close", (hadError: boolean) => {
    clientHadError = String(hadError);
    closed();
  });
});

server.on("close", () => {
  closed();
});
