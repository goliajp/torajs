// back-pressure: a write the socket cannot take whole answers false,
// 'drain' follows once it is written, and the client gets every byte
import http from "node:http";

const SIZE = 4 * 1024 * 1024;
const big = "x".repeat(SIZE);

const server = http.createServer((req, res) => {
  res.setHeader("Content-Length", String(SIZE + 4));
  const ok = res.write(big);
  console.log("write returned", ok, res.writableNeedDrain);
  if (ok) {
    res.end("done");
    return;
  }
  res.once("drain", () => {
    console.log("drain", res.writableNeedDrain);
    console.log("small write returned", res.write("do"));
    res.end("ne");
  });
});

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  http.get({ host: "127.0.0.1", port, path: "/" }, (res) => {
    let n = 0;
    let tail = "";
    res.on("data", (c: Uint8Array) => {
      n += c.length;
      for (let i = Math.max(0, c.length - 4); i < c.length; i++) tail = (tail + String.fromCharCode(c[i])).slice(-4);
    });
    res.on("end", () => {
      console.log("client got", n, tail);
      server.close();
    });
  });
});
