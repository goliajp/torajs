// EventTarget dispatch, the listener list during a dispatch (DOM
// Standard §2.10 inner invoke): a listener added during the dispatch is
// not called by it, one removed is not called any more, a `once`
// listener is removed before it runs; stopPropagation ends the dispatch
// after the capture listeners, stopImmediatePropagation right after the
// current listener; a dispatch of an event already being dispatched
// throws an InvalidStateError DOMException (§2.9 step 1), and a
// dispatched event can be dispatched again.
// The .expected follows the spec where bun 1.4.4 does not: bun still
// calls the non-capture listener after a capture listener at the target
// stopped propagation, and calls the listener of an event stopped before
// its dispatch (§2.9 invoke step 6 returns on the stop propagation flag,
// which only the end of a dispatch clears); it throws a plain Error with
// code ERR_EVENT_RECURSION for the nested dispatch.
const t = new EventTarget();
const log: string[] = [];
const late = () => log.push("added during dispatch");
const removed = () => log.push("removed during dispatch");
t.addEventListener("a", () => {
  log.push("first");
  t.addEventListener("a", late);
  t.removeEventListener("a", removed);
});
t.addEventListener("a", removed);
t.addEventListener("a", () => log.push("once"), { once: true });
t.dispatchEvent(new Event("a"));
console.log(log.join(","));
log.length = 0;
t.dispatchEvent(new Event("a"));
console.log(log.join(","));

const s = new EventTarget();
const out: string[] = [];
s.addEventListener("s", (ev: Event) => {
  out.push("capture stops");
  ev.stopPropagation();
}, true);
s.addEventListener("s", () => out.push("capture after stop"), true);
s.addEventListener("s", () => out.push("bubble"));
const se = new Event("s");
s.dispatchEvent(se);
console.log(out.join(","), se.cancelBubble);

const i = new EventTarget();
const iout: string[] = [];
i.addEventListener("i", (ev: Event) => {
  iout.push("one");
  ev.stopImmediatePropagation();
});
i.addEventListener("i", () => iout.push("two"));
i.dispatchEvent(new Event("i"));
console.log(iout.join(","));

// a stop before the dispatch holds for it; its end clears the flag
const again: string[] = [];
const g = new EventTarget();
g.addEventListener("g", () => again.push("g"));
const ge = new Event("g");
ge.stopPropagation();
g.dispatchEvent(ge);
console.log("stopped before dispatch:", again.length);
g.dispatchEvent(ge);
console.log("dispatched again:", again.length, ge.eventPhase);

const n = new EventTarget();
n.addEventListener("r", (ev: Event) => {
  try {
    n.dispatchEvent(ev);
    console.log("no throw");
  } catch (err: any) {
    console.log(err.name, err.code, err instanceof DOMException);
  }
});
n.dispatchEvent(new Event("r"));

class Emitter extends EventTarget {
  fired = 0;
  fire(type: string): boolean {
    this.fired++;
    return this.dispatchEvent(new Event(type, { cancelable: true }));
  }
}
const em = new Emitter();
em.addEventListener("go", (ev: Event) => {
  console.log("emitter", ev.target === em, ev.currentTarget instanceof Emitter);
  ev.preventDefault();
});
console.log(em.fire("go"), em.fired, em instanceof EventTarget);
console.log(Object.prototype.toString.call(em), Object.prototype.toString.call(t));
