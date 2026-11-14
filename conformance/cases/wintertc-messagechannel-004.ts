// postMessage copies the message with the structured clone algorithm
// when it is posted (HTML §9.4.4): a change on either side after that
// does not reach the other, cycles and shared references survive, and
// a value the algorithm refuses (a function, a symbol, a port not in
// the transfer list, a channel) is a DataCloneError thrown by
// postMessage.
function attempt(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e) {
    console.log(label, (e as Error).name);
  }
}
const { port1, port2 } = new MessageChannel();
const sent: any = {
  list: [1, 2],
  when: new Date(0),
  map: new Map([["k", 1]]),
  set: new Set([1]),
  bytes: new Uint8Array([7, 8]),
  err: new RangeError("bad"),
};
sent.self = sent;
sent.again = sent.list;
port2.onmessage = (e: MessageEvent) => {
  const got: any = e.data;
  console.log(got !== sent, got.list, got.list !== sent.list, got.self === got, got.again === got.list);
  console.log(got.when instanceof Date, got.when.getTime(), got.map.get("k"), got.set.has(1));
  console.log(got.bytes instanceof Uint8Array, got.bytes[1], got.err instanceof RangeError, got.err.message);
  got.list.push(3);
  console.log(sent.list.length, got.list.length);
  port2.close();
};
port1.postMessage(sent);
sent.list.push(9);
attempt("function", () => port1.postMessage(() => 1));
attempt("symbol", () => port1.postMessage(Symbol("s")));
attempt("port in message", () => port1.postMessage({ p: port1 }));
attempt("channel", () => port1.postMessage(new MessageChannel()));
