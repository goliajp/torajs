// The MessageEvent constructor (HTML §9.2.1) and the interfaces'
// surface: the init's members default to null / "" / null / [], ports
// is a frozen array of MessagePorts and source a MessagePort or null,
// anything else a TypeError; initMessageEvent re-initializes; the
// classes need new, MessagePort has no constructor, and postMessage
// needs its message and converts its transfer argument.
function attempt(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e) {
    console.log(label, (e as Error).name, e instanceof TypeError);
  }
}
const e = new MessageEvent("message", { data: { a: 1 } });
console.log(e.type, e.data.a, e.origin === "", e.lastEventId === "", e.source, e.ports.length);
console.log(e instanceof Event, String(e), Object.prototype.toString.call(e), e.isTrusted);
const e2 = new MessageEvent("x");
console.log(e2.data, e2.ports.length, Array.isArray(e2.ports), Object.isFrozen(e2.ports));
const e3 = new MessageEvent("y", { origin: "o", lastEventId: "7", bubbles: true, data: undefined });
console.log(e3.origin, e3.lastEventId, e3.bubbles, e3.data);
attempt("ports object", () => new MessageEvent("m", { ports: [{} as any] }));
attempt("ports number", () => new MessageEvent("m", { ports: 1 as any }));
attempt("source object", () => new MessageEvent("m", { source: {} as any }));
attempt("source null", () => new MessageEvent("m", { source: null }));
attempt("init number", () => new MessageEvent("m", 5 as any));
attempt("init null", () => new MessageEvent("m", null as any));
attempt("call", () => (MessageEvent as any)("m"));
const AnyMessageEvent: any = MessageEvent;
attempt("no arguments", () => new AnyMessageEvent());
const ch = new MessageChannel();
const e4 = new MessageEvent("m", { ports: [ch.port1], source: ch.port2, data: 0 });
console.log(e4.ports.length, e4.ports[0] === ch.port1, e4.source === ch.port2, e4.ports === e4.ports, e4.data);
const e5 = new MessageEvent("v");
e5.initMessageEvent("w", true, false, 42, "or", "id", null, []);
console.log(e5.type, e5.bubbles, e5.data, e5.origin, e5.lastEventId);
console.log(MessageEvent.length, MessageChannel.length, typeof MessagePort);
console.log(String(ch), String(ch.port1), Object.prototype.toString.call(ch.port2));
attempt("call channel", () => (MessageChannel as any)());
attempt("port constructor", () => new (MessagePort as any)());
attempt("post nothing", () => (ch.port1 as any).postMessage());
attempt("transfer number", () => ch.port1.postMessage(1, 5 as any));
attempt("transfer null", () => ch.port1.postMessage(1, null as any));
attempt("transfer plain object entry", () => ch.port1.postMessage(1, [{} as any]));
attempt("duplicate buffer", () => {
  const buf = new ArrayBuffer(1);
  ch.port1.postMessage(1, [buf, buf]);
});
attempt("event in message", () => ch.port1.postMessage(e));
