// AbortSignal.timeout aborts with a TimeoutError DOMException once its
// timer fires, dispatching `abort` and running onabort
const s = AbortSignal.timeout(20);
console.log(s.aborted, s.reason);
s.onabort = () => console.log("onabort");
s.addEventListener("abort", () => {
  const r: any = s.reason;
  console.log("abort", s.aborted, r instanceof DOMException, r.name, r.message, r.code);
});
setTimeout(() => console.log("later", s.aborted), 60);
const z = AbortSignal.timeout(0);
setTimeout(() => console.log("zero", z.aborted), 30);
const any = AbortSignal.any([AbortSignal.timeout(10), new AbortController().signal]);
any.addEventListener("abort", () => console.log("any", (any.reason as any).name));
