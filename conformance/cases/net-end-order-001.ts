import { createServer, connect, Socket } from "node:net";

// the order of end, finish and close on both sides of one connection
// (allowHalfOpen false on both): the client ends first, while it is
// still connecting; the server sees the peer's end first and ends its
// own side in answer. Each side logs apart; both logs print once both
// sockets closed.
const serverLog: string[] = [];
const clientLog: string[] = [];
let closes = 0;

function closed(): void {
  closes++;
  if (closes < 2) return;
  console.log("server (peer ended first): " + serverLog.join(" "));
  console.log("client (ended first): " + clientLog.join(" "));
  server.close();
}

const server = createServer();
server.on("connection", (sock: Socket) => {
  let got = "";
  sock.on("data", (chunk: Buffer) => {
    got += chunk.toString("utf8");
  });
  sock.on("end", () => {
    serverLog.push("end(" + got + ")");
  });
  sock.on("finish", () => {
    serverLog.push("finish(destroyed=" + sock.destroyed + ")");
  });
  sock.on("close", (hadError: boolean) => {
    serverLog.push("close(" + hadError + ")");
    closed();
  });
});

server.listen(0, "127.0.0.1", () => {
  const client = connect(server.address().port, "127.0.0.1");
  client.end("hi", () => {
    clientLog.push("end-cb");
  });
  client.on("connect", () => {
    clientLog.push("connect");
  });
  client.on("finish", () => {
    clientLog.push("finish(destroyed=" + client.destroyed + ")");
  });
  client.on("end", () => {
    clientLog.push("end");
  });
  client.on("close", (hadError: boolean) => {
    clientLog.push("close(" + hadError + ")");
    closed();
  });
});
