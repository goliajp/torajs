// http.get takes a URL object for its target; the server sees a
// connection before the request that comes on it
import http from "node:http";

const order: string[] = [];

const server = http.createServer((req, res) => {
  order.push("request " + req.url);
  res.end("path " + req.url);
});
server.on("connection", () => {
  order.push("connection");
});

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  const url = new URL("http://127.0.0.1:" + port + "/from-url?q=1#frag");
  http.get(url, (res) => {
    let text = "";
    res.on("data", (c) => {
      text += c;
    });
    res.on("end", () => {
      console.log("get(new URL):", res.statusCode, JSON.stringify(text));
      http.get(new URL("/second", "http://127.0.0.1:" + port), { headers: { "X-A": "1" } }, (res2) => {
        let t = "";
        res2.on("data", (c) => {
          t += c;
        });
        res2.on("end", () => {
          console.log("get(url, options):", res2.statusCode, JSON.stringify(t));
          console.log(order.join(" | "));
          server.close();
        });
      });
    });
  });
});
