// A program that reads MessageEvent and no port class: the event
// dispatches through any EventTarget, and since no value is a
// MessagePort, a ports entry or a source is a TypeError.
function attempt(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e) {
    console.log(label, (e as Error).name, e instanceof TypeError);
  }
}
const e = new MessageEvent("message", { data: [1, 2], origin: "x", lastEventId: "9" });
console.log(e.type, e.data, e.origin, e.lastEventId, e.source, e.ports.length, Object.isFrozen(e.ports));
console.log(e instanceof Event, String(e), e.bubbles, e.cancelable, e.isTrusted);
attempt("ports object", () => new MessageEvent("m", { ports: [{} as any] }));
attempt("source object", () => new MessageEvent("m", { source: {} as any }));
attempt("empty ports", () => new MessageEvent("m", { ports: [] }));
const AnyMessageEvent: any = MessageEvent;
attempt("no arguments", () => new AnyMessageEvent());
const t = new EventTarget();
t.addEventListener("message", (ev: any) => console.log("got", ev.data, ev instanceof MessageEvent));
t.dispatchEvent(new MessageEvent("message", { data: "hi" }));
