// addEventListener alone does not start a port (HTML §9.4.5): its
// messages wait in the port message queue until start(), and a port
// that is never started does not keep the process open. bun 1.4.4
// dispatches to such a listener without start(); the expected output
// follows the standard. The port closes from its last message's
// listener: a close timer racing the start timer would depend on the
// order of two task sources, which the standard leaves to the host.
const { port1, port2 } = new MessageChannel();
port2.addEventListener("message", (e: MessageEvent) => {
  console.log("got", e.data);
  if (e.data === 2) {
    console.log("close");
    port2.close();
  }
});
port1.postMessage(1);
port1.postMessage(2);
setTimeout(() => {
  console.log("start");
  port2.start();
}, 5);
const other = new MessageChannel();
other.port2.addEventListener("message", (e: MessageEvent) => console.log("never", e.data));
other.port1.postMessage("waits");
console.log("sync");
