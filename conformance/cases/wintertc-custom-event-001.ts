// CustomEvent (DOM Standard §2.4): an Event carrying `detail`, which
// defaults to null, dispatched through an EventTarget like any event.
// `initCustomEvent` re-initializes it outside a dispatch and does
// nothing during one. bun agrees; Node 26 has no `initCustomEvent`.
const e = new CustomEvent("ping", { detail: { n: 1 } });
console.log(e.type, e.detail.n, e instanceof Event, e instanceof CustomEvent);
const t = new EventTarget();
t.addEventListener("ping", (ev) => {
  const c = ev as CustomEvent;
  console.log("got", c.detail.n, c.target === t, c.eventPhase);
  c.initCustomEvent("changed", true, true, 9);
  console.log("during", c.type, c.detail.n);
});
console.log(t.dispatchEvent(e));
const d = new CustomEvent("x");
console.log(d.detail, d.bubbles, d.cancelable);
console.log(Object.prototype.toString.call(d), String(d));
d.initCustomEvent("y", true, true, 5);
console.log(d.type, d.bubbles, d.cancelable, d.detail);
console.log(typeof CustomEvent, typeof globalThis.CustomEvent);
const e3 = new CustomEvent("z", { detail: null, bubbles: true, cancelable: true });
console.log(e3.detail, e3.bubbles, e3.cancelable);
const e4 = new CustomEvent("u", { detail: undefined });
console.log(e4.detail);
const e5 = new CustomEvent("v", { detail: [1, 2, 3] });
t.addEventListener("v", (ev) => {
  ev.preventDefault();
  console.log("sum", (ev as CustomEvent).detail.reduce((a: number, b: number) => a + b, 0));
});
console.log(t.dispatchEvent(e5), e5.defaultPrevented);
const e6 = new CustomEvent("w", { detail: "s", cancelable: true });
t.addEventListener("w", (ev) => ev.preventDefault());
console.log(t.dispatchEvent(e6), e6.defaultPrevented, e6.detail);
