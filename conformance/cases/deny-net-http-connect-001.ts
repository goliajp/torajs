// A program built with --deny-net has no net-out capability: the link
// put a refusal in place of the kernel a client request connects
// through, so nothing is sent and the request's `error` event carries
// an Error named NotCapable whose message names the capability, the
// form fetch's refusal takes. Deno 2.9.8 run without --allow-net emits
// the same: a NotCapable error on the request, with no `code`. Bun has
// no such flag, so the expected output is written by hand from that
// rule; the port is one nothing listens on, so a request that did leave
// would still not answer the same way.
//
// build-flags: --deny-net

import http from "node:http";

const req = http.request({ host: "127.0.0.1", port: 1, path: "/", method: "POST" }, (res) => {
  console.log("response", res.statusCode);
});
req.on("error", (e: any) => {
  console.log("request", e instanceof Error, e.name);
  console.log(e.message);
  console.log(String(e));
  console.log(e.code);
});
req.end("body");
console.log("request returned");

http
  .get("http://127.0.0.1:1/x", (res) => console.log("response", res.statusCode))
  .on("error", (e: any) => console.log("get", e.name, e.message));
