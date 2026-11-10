// AbortSignal.any (DOM Standard §3.2 create a dependent abort signal)
// and the `signal` member of addEventListener's options (§2.7 add an
// event listener): an already aborted source gives an aborted signal
// with its reason; a dependent signal follows its sources, flattened
// through another dependent signal, and fires after the source it
// follows; a listener registered with a signal is removed when the
// signal aborts, and is not registered when it already has.
const a = new AbortController();
const b = new AbortController();
const any1 = AbortSignal.any([a.signal, b.signal]);
const any2 = AbortSignal.any([any1]);
const log: string[] = [];
a.signal.addEventListener("abort", () => log.push("a"));
b.signal.addEventListener("abort", () => log.push("b"));
any1.addEventListener("abort", () => log.push("any1 " + any1.reason));
any2.addEventListener("abort", () => log.push("any2 " + any2.reason));
console.log(any1.aborted, any2.aborted);
b.abort("from b");
console.log(log.join(","));
console.log(any1.aborted, any2.aborted, a.signal.aborted, any1.reason === b.signal.reason);
a.abort("from a");
console.log(log.join(","), any1.reason);

const early = AbortSignal.any([new AbortController().signal, AbortSignal.abort("early")]);
console.log(early.aborted, early.reason);
const none = AbortSignal.any([]);
console.log(none.aborted);

const t = new EventTarget();
const ac = new AbortController();
let calls = 0;
t.addEventListener("tick", () => calls++, { signal: ac.signal });
t.dispatchEvent(new Event("tick"));
t.dispatchEvent(new Event("tick"));
ac.abort();
t.dispatchEvent(new Event("tick"));
console.log("calls", calls);
t.addEventListener("tick", () => calls++, { signal: ac.signal });
t.dispatchEvent(new Event("tick"));
console.log("aborted signal registers nothing", calls);

// the same callback can be registered again once the signal removed it
const f = () => calls++;
const c2 = new AbortController();
t.addEventListener("t2", f, { signal: c2.signal });
c2.abort();
t.addEventListener("t2", f);
t.dispatchEvent(new Event("t2"));
console.log("re-added", calls);

try {
  const bad: any = { signal: 1 };
  t.addEventListener("t3", () => {}, bad);
  console.log("accepted");
} catch (err: any) {
  console.log(err instanceof TypeError);
}
