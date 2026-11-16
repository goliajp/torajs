// three requests written at once on one connection: the server answers
// them in order, and closes after the one that asks it to
import http from "node:http";
import { connect, Socket } from "node:net";

const server = http.createServer();
server.on("request", (req: any, res: any) => {
  console.log("server:", req.method, req.url);
  res.end("body of " + req.url);
});

// each response's status line and body, framed by its content-length
function responses(text: string): string[] {
  const out: string[] = [];
  let pos = 0;
  while (pos < text.length) {
    const head = text.indexOf("\r\n\r\n", pos);
    if (head < 0) {
      out.push("unframed: " + JSON.stringify(text.slice(pos)));
      break;
    }
    const lines = text.slice(pos, head).split("\r\n");
    let length = -1;
    for (const line of lines) {
      const colon = line.indexOf(":");
      if (colon > 0 && line.slice(0, colon).toLowerCase() === "content-length") length = parseInt(line.slice(colon + 1).trim(), 10);
    }
    if (length < 0) {
      out.push(lines[0] + " without a content-length");
      break;
    }
    out.push(lines[0] + " " + JSON.stringify(text.slice(head + 4, head + 4 + length)));
    pos = head + 4 + length;
  }
  return out;
}

server.listen(0, "127.0.0.1", () => {
  const c = connect((server.address() as any).port, "127.0.0.1");
  let text = "";
  c.setEncoding("latin1");
  c.on("data", (chunk: string) => {
    text += chunk;
  });
  c.on("end", () => {
    for (const r of responses(text)) console.log("client:", r);
    server.close();
  });
  c.on("connect", () => {
    c.write(
      "GET /one HTTP/1.1\r\nHost: localhost\r\n\r\n" +
        "GET /two HTTP/1.1\r\nHost: localhost\r\n\r\n" +
        "GET /three HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
    );
  });
});
