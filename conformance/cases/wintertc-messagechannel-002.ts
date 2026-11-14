// onmessage and addEventListener on a MessagePort (HTML §9.4.5): the
// handler is a listener added when it is first set, so it runs between
// the listeners added before and after it; setting it starts the port,
// and start() twice is one start. A handler set back to null hears
// nothing, and reads null.
const a = new MessageChannel();
const seen: string[] = [];
a.port2.addEventListener("message", (e: MessageEvent) => {
  seen.push("listener1:" + e.data);
});
a.port2.onmessage = (e: MessageEvent) => {
  seen.push("handler:" + e.data);
};
a.port2.addEventListener("message", (e: MessageEvent) => {
  seen.push("listener2:" + e.data);
});
a.port1.postMessage(1);
a.port1.postMessage(2);

const b = new MessageChannel();
b.port2.addEventListener("message", (e: MessageEvent) => {
  console.log("b listener", e.data, typeof b.port2.onmessage);
});
b.port2.start();
b.port2.start();
b.port1.postMessage("x");

const c = new MessageChannel();
const h = (e: MessageEvent) => console.log("c handler", e.data);
c.port2.onmessage = h;
console.log(c.port2.onmessage === h, c.port2.onmessageerror);
c.port2.onmessage = null;
console.log(c.port2.onmessage);
c.port1.postMessage("unheard");

setTimeout(() => {
  console.log(seen.join(" "));
  a.port2.close();
  b.port2.close();
}, 5);
