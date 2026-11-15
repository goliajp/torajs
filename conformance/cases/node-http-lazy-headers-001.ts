// IncomingMessage builds headers and headersDistinct from rawHeaders on
// the first read, keeps the object it built, and takes an assignment
import http from "node:http";

const mine = ["x-multi", "content-type", "cookie", "x-one", "x-case"];

function pick(raw: string[]): string[] {
  const out: string[] = [];
  for (let i = 0; i + 1 < raw.length; i += 2) {
    if (mine.indexOf(raw[i].toLowerCase()) >= 0) out.push(raw[i] + "=" + raw[i + 1]);
  }
  return out;
}

const server = http.createServer((req, res) => {
  console.log("raw:", JSON.stringify(pick(req.rawHeaders)));
  const d = req.headersDistinct;
  console.log("distinct first:", JSON.stringify(d["x-multi"]), JSON.stringify(d["content-type"]), JSON.stringify(d["cookie"]));
  const h = req.headers;
  console.log("multi:", h["x-multi"]);
  console.log("content-type:", h["content-type"]);
  console.log("cookie:", h.cookie);
  console.log("one:", h["x-one"], "case:", h["x-case"]);
  console.log("keys:", JSON.stringify(Object.keys(h).filter((k) => mine.indexOf(k) >= 0)));
  console.log("same object:", req.headers === h, req.headersDistinct === d);
  h["x-added"] = "kept";
  console.log("mutation kept:", req.headers["x-added"]);
  req.headers = { replaced: "yes" };
  console.log("after assign:", JSON.stringify(req.headers));
  req.headersDistinct = { replaced: ["yes"] };
  console.log("distinct after assign:", JSON.stringify(req.headersDistinct));
  console.log("raw untouched:", pick(req.rawHeaders).length);
  res.setHeader("Set-Cookie", ["s=1", "s=2"]);
  res.setHeader("X-R", ["p", "q"]);
  res.end("ok");
});

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  const req = http.request(
    {
      host: "127.0.0.1",
      port: port,
      path: "/",
      headers: {
        "X-Multi": ["a", "b", "c"],
        "Content-Type": ["text/plain", "text/html"],
        Cookie: ["a=1", "b=2"],
        "X-One": "1",
        "X-CASE": "Upper",
      },
    },
    (res) => {
      console.log("set-cookie:", JSON.stringify(res.headers["set-cookie"]));
      console.log("x-r:", res.headers["x-r"]);
      console.log("distinct set-cookie:", JSON.stringify(res.headersDistinct["set-cookie"]));
      console.log("distinct x-r:", JSON.stringify(res.headersDistinct["x-r"]));
      res.on("data", () => {});
      res.on("end", () => {
        server.close();
      });
    },
  );
  req.end();
});
