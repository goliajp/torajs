// The body kernel copies a data event's bytes into the Uint8Array it
// is given. A view over an immutable ArrayBuffer (TC39
// proposal-immutable-arraybuffer) takes none of them: the kernel
// answers 0 and the buffer keeps its bytes, while a mutable view
// still gets the next event's bytes. The kernels are torajs's own, so
// bun has no oracle; this file's .expected follows the proposal text.

const iab = new Uint8Array([1, 2, 3, 4]).buffer.transferToImmutable();
const view = new Uint8Array(iab);
const listener = __torajs_net_stream_listen("127.0.0.1", 0, 4);
const port = __torajs_net_local_port(listener);
const client = __torajs_net_stream_connect("127.0.0.1", port);
let peer = -1;
let seen = 0;
while (seen < 2) {
  await __torajs_net_stream_wait();
  for (;;) {
    const ev = __torajs_net_stream_next();
    if (ev.length === 0) break;
    const id = Number(ev[1]);
    if (ev[0] === "accepted") {
      peer = id;
    } else if (ev[0] === "connect" && id === client) {
      __torajs_net_send(client, "WXYZ", 0);
    } else if (ev[0] === "data" && seen === 0) {
      seen = 1;
      console.log("data", ev[2]);
      console.log("copied", __torajs_net_body(view));
      console.log(view.join(","), iab.immutable, iab.byteLength);
      __torajs_net_send(client, "PQ", 0);
    } else if (ev[0] === "data") {
      seen = 2;
      const out = new Uint8Array(Number(ev[2]));
      console.log("copied", __torajs_net_body(out));
      console.log(out.join(","));
      break;
    }
  }
}
__torajs_net_stream_destroy(client);
__torajs_net_stream_destroy(peer);
__torajs_net_close(listener);
console.log(view.join(","));
