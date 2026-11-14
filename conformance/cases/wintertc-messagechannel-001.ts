// MessageChannel basics (HTML §9.4): a message posted on one port is a
// trusted MessageEvent on the other, dispatched in a later task (after
// the microtasks of the posting one), with an empty origin and
// lastEventId, a null source and no ports; both directions work.
const { port1, port2 } = new MessageChannel();
port2.onmessage = (e: MessageEvent) => {
  console.log("port2", e.data, e.constructor.name, e instanceof Event, e instanceof MessageEvent);
  console.log(e.type, e.origin === "", e.lastEventId === "", e.source, e.ports.length);
  console.log(e.target === port2, e.currentTarget === port2, e.isTrusted, e.bubbles, e.cancelable);
  port2.postMessage("reply to " + e.data);
};
port1.onmessage = (e: MessageEvent) => {
  console.log("port1", e.data);
  port1.close();
};
port1.postMessage("hello");
Promise.resolve().then(() => console.log("microtask"));
console.log("sync", port1 instanceof MessagePort, port1 instanceof EventTarget, port1 === port1);
