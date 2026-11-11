import http from "node:http";

const server = http.createServer((req, res) => {
  let body = "";
  req.setEncoding("utf8");
  req.on("data", (chunk: string) => {
    body += chunk;
  });
  req.on("end", () => {
    console.log("server:", req.method, req.url, req.httpVersion);
    console.log("server x-echo:", req.headers["x-echo"]);
    console.log("server body:", JSON.stringify(body));
    res.statusCode = req.method === "POST" ? 201 : 200;
    res.setHeader("Content-Type", "text/plain");
    res.setHeader("X-Echo", String(req.headers["x-echo"]));
    res.end(req.method + " " + req.url + " " + body);
  });
});

function get(port: number, done: () => void): void {
  http.get({ host: "127.0.0.1", port: port, path: "/hello?x=1", headers: { "X-Echo": "one" } }, (res) => {
    let text = "";
    res.setEncoding("utf8");
    res.on("data", (chunk: string) => {
      text += chunk;
    });
    res.on("end", () => {
      console.log("client:", res.statusCode, res.headers["content-type"], res.headers["x-echo"]);
      console.log("client body:", JSON.stringify(text));
      done();
    });
  });
}

function post(port: number, done: () => void): void {
  const req = http.request(
    { host: "127.0.0.1", port: port, path: "/submit", method: "POST", headers: { "X-Echo": "two" } },
    (res) => {
      let text = "";
      res.setEncoding("utf8");
      res.on("data", (chunk: string) => {
        text += chunk;
      });
      res.on("end", () => {
        console.log("client:", res.statusCode, res.headers["content-type"], res.headers["x-echo"]);
        console.log("client body:", JSON.stringify(text));
        done();
      });
    },
  );
  req.write("hello ");
  req.end("world");
}

server.on("close", () => {
  console.log("server closed");
});
server.listen(0, () => {
  const port = (server.address() as any).port;
  console.log("listening:", typeof port);
  get(port, () => {
    post(port, () => {
      server.close(() => {
        console.log("close callback");
      });
    });
  });
});
