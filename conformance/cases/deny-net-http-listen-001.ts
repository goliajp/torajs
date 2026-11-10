// A program built with --deny-net has no net-listen capability: the
// link put a refusal in place of the kernel `listen` binds through, so
// no socket is opened, the server never reports `listening`, and the
// `error` event (where Node delivers a failed listen) carries an Error
// named NotCapable whose message names the capability, the form fetch's
// refusal takes. Deno 2.9.8 run without --allow-net raises a NotCapable
// error for this listen too (`Requires net access to "127.0.0.1:0"`),
// thrown from a tick instead of emitted; bun has no such flag, so the
// expected output is written by hand from that rule.
//
// build-flags: --deny-net

import http from "node:http";

const server = http.createServer((req, res) => {
  res.end("served");
});
server.on("listening", () => console.log("listening"));
server.on("error", (e: any) => {
  console.log(e instanceof Error, e.name);
  console.log(e.message);
  console.log(String(e));
  console.log(e.code, e.syscall);
  console.log(server.listening, server.address());
});
server.listen(0, "127.0.0.1");
console.log("listen returned", server.listening);
