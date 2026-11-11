// a request body arrives as Buffer chunks, so `body += chunk` builds the
// text (UTF-8 decoded); a Cookie array goes out on one line joined by
// "; ", any other array as repeated lines a server joins with ", "; a
// Buffer written goes out as its bytes
import http from "node:http";

const server = http.createServer((req, res) => {
  let body = "";
  let kind = "";
  req.on("data", (chunk) => {
    kind = chunk.constructor.name + " " + (chunk instanceof Uint8Array);
    body += chunk;
  });
  req.on("end", () => {
    console.log("chunk:", kind);
    console.log("body:", JSON.stringify(body), typeof body);
    console.log("cookie:", JSON.stringify(req.headers.cookie));
    console.log("x-dup:", JSON.stringify(req.headers["x-dup"]), JSON.stringify(req.headersDistinct["x-dup"]));
    res.write(new TextEncoder().encode("é"));
    res.end(body);
  });
});

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  const req = http.request(
    { host: "127.0.0.1", port, method: "POST", path: "/post", headers: { Cookie: ["a=1", "b=2"], "X-Dup": ["p", "q"] } },
    (res) => {
      let text = "";
      res.on("data", (c) => {
        text += c;
      });
      res.on("end", () => {
        console.log("response:", res.statusCode, JSON.stringify(text));
        server.close();
      });
    },
  );
  req.write("héllo ");
  req.end("wörld");
});
