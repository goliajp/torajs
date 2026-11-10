// a FinalizationRegistry made before the server listens and another
// made while it serves: both wait sources live in one program, the
// server answers, and the process ends once the server is closed
import http from "node:http";

const kept: object[] = [];
const early = new FinalizationRegistry((held: string) => {
  console.log("early cleanup:", held);
});
const a = { name: "a" };
kept.push(a);
early.register(a, "a", a);

let late: FinalizationRegistry<string> | undefined = undefined;

const server = http.createServer((req, res) => {
  if (late === undefined) {
    late = new FinalizationRegistry((held: string) => {
      console.log("late cleanup:", held);
    });
    const b = { name: "b" };
    kept.push(b);
    late.register(b, "b", b);
  }
  res.setHeader("Content-Type", "text/plain");
  res.end("seen " + req.url);
});

function ask(port: number, path: string, done: () => void): void {
  http.get({ host: "127.0.0.1", port: port, path: path }, (res) => {
    let text = "";
    res.setEncoding("utf8");
    res.on("data", (chunk: string) => {
      text += chunk;
    });
    res.on("end", () => {
      console.log("client:", path, res.statusCode, JSON.stringify(text));
      done();
    });
  });
}

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  ask(port, "/one", () => {
    ask(port, "/two", () => {
      console.log("unregister:", early.unregister(a), late !== undefined && late.unregister(kept[1]));
      server.close(() => {
        console.log("closed, kept", kept.length);
      });
    });
  });
});
