// Transfer (HTML §9.4.4): a port in the transfer list arrives in the
// event's ports as a new port object entangled with the old one's
// peer, with the messages queued for it, and the old one is detached
// (transferring it again is a DataCloneError, as is transferring the
// sending port); a transferred ArrayBuffer arrives with its bytes and
// is left detached. The transfer argument may also be an options
// object.
function attempt(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
const a = new MessageChannel();
const b = new MessageChannel();
b.port2.onmessage = (e: MessageEvent) => {
  console.log("b got", e.data, e.ports.length, e.ports[0] === a.port2, e.ports[0] instanceof MessagePort);
  const p: MessagePort = e.ports[0];
  p.onmessage = (x: MessageEvent) => {
    console.log("p got", x.data);
    p.postMessage("back through p");
  };
};
a.port1.onmessage = (e: MessageEvent) => {
  console.log("a.port1 got", e.data);
  a.port1.close();
  b.port2.close();
};
b.port1.postMessage("take", [a.port2]);
a.port1.postMessage("via");
attempt("again", () => b.port1.postMessage("again", [a.port2]));
attempt("source port", () => a.port1.postMessage("self", [a.port1]));

const buf = new ArrayBuffer(8);
new Uint8Array(buf)[3] = 5;
const c = new MessageChannel();
c.port2.onmessage = (e: MessageEvent) => {
  if (e.data instanceof ArrayBuffer) {
    console.log("buffer", e.data.byteLength, new Uint8Array(e.data)[3]);
  } else {
    console.log("value", e.data);
  }
};
c.port1.postMessage(buf, [buf]);
console.log("detached", buf.byteLength);
c.port1.postMessage(1, { transfer: [] });
setTimeout(() => c.port2.close(), 5);
