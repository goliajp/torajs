import http from "node:http";

const n = parseInt(process.argv[2], 10);
const inFlight = parseInt(process.argv[3], 10);
const label = process.argv[4];

const server = http.createServer((req, res) => {
  const id = parseInt(String(req.url).slice(6), 10);
  const record = { id: id, name: label + "-" + id, score: id * 3, tags: ["a", "b"], active: (id & 1) === 0 };
  res.setHeader("Content-Type", "application/json");
  res.end(JSON.stringify(record));
});

let started = 0;
let finished = 0;
let scores = 0;
let names = 0;

function request(port: number): void {
  const path = "/item/" + started;
  started = started + 1;
  const req = http.request(
    {
      host: "127.0.0.1",
      port: port,
      path: path,
      method: "GET",
      agent: false,
      headers: { Connection: "close" },
    },
    (res) => {
      let text = "";
      res.setEncoding("utf8");
      res.on("data", (chunk: string) => {
        text += chunk;
      });
      res.on("end", () => {
        const record = JSON.parse(text);
        scores = scores + record.score;
        names = names + record.name.length;
        finished = finished + 1;
        if (started < n) {
          request(port);
        } else if (finished === n) {
          console.log(scores, names);
          server.close();
        }
      });
    },
  );
  req.end();
}

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  for (let k = 0; k < inFlight && k < n; k = k + 1) request(port);
});
