// request headers named after Object.prototype members keep their own
// values in IncomingMessage.headers and headersDistinct, repeated names
// merge; headers keeps Object.prototype and drops `__proto__`, while
// headersDistinct has a null prototype and keeps `__proto__` as its own key
import http from "node:http";

const mine = ["constructor", "__proto__", "tostring", "hasownproperty", "valueof", "x-a", "set-cookie"];

function own(o: any, k: string): string {
  const d = Object.getOwnPropertyDescriptor(o, k);
  if (d === undefined) return "absent";
  return JSON.stringify(d.value);
}

const server = http.createServer((req, res) => {
  const h: any = req.headers;
  for (const k of mine) console.log("headers", k, own(h, k));
  console.log("headers keys", JSON.stringify(Object.keys(h).filter((k) => mine.indexOf(k) >= 0).sort()));
  console.log("headers proto", Object.getPrototypeOf(h) === Object.prototype);
  const d: any = req.headersDistinct;
  for (const k of mine) console.log("distinct", k, own(d, k));
  console.log("distinct keys", JSON.stringify(Object.keys(d).filter((k) => mine.indexOf(k) >= 0).sort()));
  console.log("distinct proto", Object.getPrototypeOf(d) === Object.prototype);
  res.end("ok");
});

server.listen(0, "127.0.0.1", () => {
  const port = (server.address() as any).port;
  const req = http.request(
    {
      host: "127.0.0.1",
      port: port,
      path: "/",
      agent: false,
      headers: {
        Connection: "close",
        constructor: "hc",
        ["__proto__"]: "hp",
        toString: "ht",
        hasOwnProperty: "hh",
        valueOf: "hv",
        "X-A": ["a1", "a2"],
        "Set-Cookie": ["s1", "s2"],
      },
    },
    (res) => {
      res.on("data", () => {});
      res.on("end", () => {
        server.close();
      });
    },
  );
  req.end();
});
