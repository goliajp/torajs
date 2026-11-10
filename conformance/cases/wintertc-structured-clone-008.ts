// structuredClone: a program's own classes named Headers and Event are no
// platform classes and copy as plain objects, while the injected
// AbortController and its AbortSignal still refuse
class Headers {
  a = 1;
  b = "two";
}
const h = structuredClone(new Headers());
console.log(h instanceof Headers, JSON.stringify(h));
class Event {
  type: string;
  constructor(type: string) {
    this.type = type;
  }
}
const ev = structuredClone(new Event("x"));
console.log(ev instanceof Event, JSON.stringify(ev));
const ac = new AbortController();
function tryClone(label: string, v: any): void {
  try {
    structuredClone({ v });
    console.log(label, "cloned");
  } catch (e: any) {
    console.log(label, e instanceof DOMException, e.name);
  }
}
tryClone("controller", ac);
tryClone("signal", ac.signal);
// a user class that merely has an Event's shape copies its own keys
class Fake {
  type = "x";
  bubbles = false;
}
console.log(JSON.stringify(structuredClone(new Fake())));
