import http from "node:http";

const n = parseInt(process.argv[2], 10);
const inFlight = parseInt(process.argv[3], 10);
const prefix = process.argv[4];

const server = http.createServer((req, res) => {
  let body = "";
  req.setEncoding("utf8");
  req.on("data", (chunk: string) => {
    body += chunk;
  });
  req.on("end", () => {
    res.setHeader("Content-Type", "text/plain");
    res.end(body);
  });
});

let started = 0;
let finished = 0;
let matched = 0;
let total = 0;

function request(port: number): void {
  const body = prefix + started;
  started = started + 1;
  const req = http.request(
    {
      host: "127.0.0.1",
      port: port,
      path: "/echo",
      method: "POST",
      agent: false,
      headers: { Connection: "close", "Content-Type": "text/plain" },
    },
    (res) => {
      let text = "";
      res.setEncoding("utf8");
      res.on("data", (chunk: string) => {
        text += chunk;
      });
      res.on("end", () => {
        if (res.statusCode === 200 && text === body) matched = matched + 1;
        total = total + text.length;
        finished = finished + 1;
        if (started < n) {
          request(port);
        } else if (finished === n) {
          console.log(matched, total);
          server.close();
        }
      });
    },
  );
  req.end(body);
}

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  for (let k = 0; k < inFlight && k < n; k = k + 1) request(port);
});
