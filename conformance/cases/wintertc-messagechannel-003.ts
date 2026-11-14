// The order of message tasks against microtasks and timers: each
// message is its own task, so the microtasks a handler queues run
// before the next message; the messages posted by the main script and
// its microtasks come before a timer armed before them, and a message
// posted by a timer callback comes before a timer that callback arms.
const { port1, port2 } = new MessageChannel();
port2.onmessage = (e: MessageEvent) => {
  console.log("message", e.data);
  queueMicrotask(() => console.log("microtask after", e.data));
};
setTimeout(() => {
  console.log("timeout 0");
  port1.postMessage("from timeout");
  setTimeout(() => {
    console.log("timeout after");
    port2.close();
  }, 0);
}, 0);
port1.postMessage(1);
Promise.resolve().then(() => console.log("promise"));
port1.postMessage(2);
queueMicrotask(() => {
  console.log("queueMicrotask");
  port1.postMessage(3);
});
console.log("sync");
