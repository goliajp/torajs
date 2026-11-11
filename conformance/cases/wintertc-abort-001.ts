// AbortController and AbortSignal (DOM Standard §3.1, §3.2): the
// default reason is an AbortError DOMException, a given reason is kept
// as is, a second abort changes nothing, the abort event fires once
// and onabort sees it, throwIfAborted throws the reason, and an
// AbortSignal cannot be constructed.
const ac = new AbortController();
const signal = ac.signal;
console.log(signal.aborted, signal.reason, ac.signal === signal);
signal.throwIfAborted();
console.log("not aborted: no throw");
const order: string[] = [];
signal.onabort = (ev: Event) => order.push("onabort " + ev.type + " " + (ev.target === signal));
signal.addEventListener("abort", (ev: Event) => order.push("listener " + signal.aborted + " " + ev.isTrusted));
ac.abort();
console.log(order.join(" | "));
const r: any = signal.reason;
console.log(signal.aborted, r instanceof DOMException, r.name, r.code);
ac.abort("again");
console.log(order.length, signal.reason === r);
try {
  signal.throwIfAborted();
} catch (err) {
  console.log("throwIfAborted throws the reason:", err === r);
}

const custom = new AbortController();
const why = { why: "custom" };
custom.abort(why);
console.log(custom.signal.reason === why);
const undef = new AbortController();
undef.abort(undefined);
console.log(undef.signal.reason instanceof DOMException);

const pre = AbortSignal.abort();
console.log(pre.aborted, pre.reason instanceof DOMException, pre.reason.name);
const preReason = AbortSignal.abort(42);
console.log(preReason.reason);

// onabort set to a non-callable is null
const h = new AbortController();
h.signal.onabort = () => console.log("replaced, not called");
h.signal.onabort = (ev: Event) => console.log("only handler", ev.type);
console.log(typeof h.signal.onabort);
h.abort();
h.signal.onabort = null;
console.log(h.signal.onabort);

try {
  const C: any = AbortSignal;
  new C();
  console.log("constructed");
} catch (err: any) {
  console.log(err instanceof TypeError);
}
console.log(signal instanceof EventTarget, Object.prototype.toString.call(ac), Object.prototype.toString.call(signal));
