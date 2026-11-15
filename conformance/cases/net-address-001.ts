import { createServer, connect, Socket } from "node:net";

// both ends of one loopback connection name each other: the accepted
// socket's remote end is the client's local end, and its local end is
// the listener's address. Ports are picked by the kernel, so they are
// compared, not printed. Each side logs apart; both logs print once
// both sockets closed.
console.log("unconnected address " + JSON.stringify(new Socket().address()));

const serverLog: string[] = [];
const clientLog: string[] = [];
let closes = 0;

function closed(): void {
  closes++;
  if (closes < 2) return;
  for (const line of serverLog) console.log(line);
  for (const line of clientLog) console.log(line);
  server.close();
}

const server = createServer();
server.on("connection", (sock: Socket) => {
  const local = sock.address() as any;
  serverLog.push("server local " + local.address + " " + local.family + " same port " + (local.port === port));
  serverLog.push("server remote " + sock.remoteAddress + " " + sock.remoteFamily + " port set " + (typeof sock.remotePort === "number"));
  sock.on("data", (chunk: Buffer) => {
    // the client sends its local port
    serverLog.push("server remote port is the client's local port " + (String(sock.remotePort) === chunk.toString("utf8")));
    sock.end();
  });
  sock.on("close", () => {
    closed();
  });
});

let port = 0;
server.listen(0, "127.0.0.1", () => {
  const a = server.address();
  port = a === null ? 0 : a.port;
  console.log("server address " + (a === null ? "none" : a.address + " " + a.family));
  const client = connect(port, "127.0.0.1");
  client.on("connect", () => {
    clientLog.push("client remote " + client.remoteAddress + " " + client.remoteFamily + " same port " + (client.remotePort === port));
    clientLog.push("client local " + client.localAddress + " " + client.localFamily);
    client.write(String(client.localPort));
  });
  clientLog.push("client remote while connecting " + client.remoteAddress);
  client.resume();
  client.on("close", () => {
    clientLog.push("client closed, remote still " + client.remoteAddress);
    closed();
  });
});
