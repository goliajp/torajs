import { createServer, connect, Socket } from "node:net";

// each side logs in its own order; the two logs print once both sides closed
const serverLog: string[] = [];
const clientLog: string[] = [];
let closed = 0;

function done(): void {
  closed++;
  if (closed < 3) return;
  console.log("server: " + serverLog.join(" | "));
  console.log("client: " + clientLog.join(" | "));
}

const server = createServer();
server.on("connection", (sock: Socket) => {
  let echoed = 0;
  sock.on("data", (chunk: Buffer) => {
    echoed += chunk.length;
    sock.write(chunk);
  });
  sock.on("end", () => {
    serverLog.push("end after " + echoed + " bytes");
  });
  sock.on("close", (hadError: boolean) => {
    serverLog.push("socket close " + hadError);
    server.close(() => {
      serverLog.push("server close");
      done();
    });
    done();
  });
});

server.listen(0, "127.0.0.1", () => {
  const port: number = server.address().port;
  console.log("listening on a port:", port > 0);
  const parts = ["alpha ", "beta ", "gamma ", "delta"];
  const want = parts.join("").length;
  let got = "";
  const client = connect(port, "127.0.0.1");
  client.on("connect", () => {
    clientLog.push("connect");
    for (const p of parts) client.write(p);
  });
  client.on("data", (chunk: Buffer) => {
    got += chunk.toString();
    if (got.length === want) {
      clientLog.push("got " + JSON.stringify(got));
      client.end();
    }
  });
  client.on("end", () => {
    clientLog.push("end");
  });
  client.on("close", (hadError: boolean) => {
    clientLog.push("close " + hadError + " read " + client.bytesRead + " wrote " + client.bytesWritten);
    done();
  });
});
