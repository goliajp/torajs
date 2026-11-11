// structuredClone: Headers, Event, EventTarget, AbortSignal and
// AbortController are platform objects with no serialization steps, so
// cloning one (nested, or a subclass instance) is a DataCloneError
function tryClone(label: string, v: any): void {
  try {
    const c = structuredClone(v);
    console.log(label, "cloned", typeof c);
  } catch (e: any) {
    console.log(label, e instanceof DOMException, e.name);
  }
}
tryClone("headers", new Headers({ a: "1" }));
tryClone("event", new Event("x"));
tryClone("target", new EventTarget());
const c = new AbortController();
tryClone("controller", c);
tryClone("signal", c.signal);
tryClone("nested", { h: [new Event("y")] });
class MyEvent extends Event {}
tryClone("subclass", new MyEvent("z"));
tryClone("plain", { a: 1 });
