// PromiseRejectionEvent (HTML §8.1.7.4): the init and its promise member
// are required (a TypeError otherwise), reason defaults to undefined.
// bun 1.4.4 has no PromiseRejectionEvent, so the expected output is
// written from the spec.
const p = Promise.reject(1);
p.catch(() => {});
const r = new PromiseRejectionEvent("unhandledrejection", { promise: p, reason: "why", cancelable: true });
console.log(r.type, r.promise === p, r.reason, r.cancelable, String(r), r instanceof Event);
const r2 = new PromiseRejectionEvent("x", { promise: p });
console.log(r2.reason);
try {
  new (PromiseRejectionEvent as any)("x", {});
  console.log("no throw");
} catch (x: any) {
  console.log(x.name, x instanceof TypeError);
}
try {
  new (PromiseRejectionEvent as any)("x");
  console.log("no throw");
} catch (x: any) {
  console.log(x.name);
}
try {
  new (PromiseRejectionEvent as any)("x", { promise: 5 });
  console.log("no throw");
} catch (x: any) {
  console.log(x.name);
}
const t = new EventTarget();
t.addEventListener("unhandledrejection", (ev) => console.log("got", (ev as PromiseRejectionEvent).reason));
t.dispatchEvent(new PromiseRejectionEvent("unhandledrejection", { promise: p, reason: 7 }));
console.log(typeof PromiseRejectionEvent, PromiseRejectionEvent.name);
