// The error event reportError fires at the global object (HTML §8.1.4.6
// report an exception, WinterTC Minimum Common API §6): `onerror` is an
// OnErrorEventHandler, called with the event's message, filename,
// lineno, colno and error, which cancels the event by returning true;
// a listener added with addEventListener gets the trusted, cancelable
// ErrorEvent. A canceled error is not reported, so the run ends with 0.
// bun 1.4.4 ignores both and ends with 1, so the expected output is
// written from the spec.
console.log(typeof onerror, onerror);
const err = new Error("boom");
let cancel = true;
onerror = (message: any, filename: any, lineno: any, colno: any, error: any) => {
  console.log("onerror", message, JSON.stringify(filename), lineno, colno, error === err);
  return cancel;
};
addEventListener("error", (e: any) => {
  console.log("listener", e.type, e instanceof ErrorEvent, e.message, e.error === err);
  console.log("flags", e.cancelable, e.isTrusted, e.defaultPrevented);
});
reportError(err);
console.log("after");
// a handler that returns anything but true leaves the event alone
cancel = false;
const seen: string[] = [];
const once = (e: any) => {
  seen.push(String(e.defaultPrevented));
  e.preventDefault();
};
addEventListener("error", once);
reportError("second");
removeEventListener("error", once);
console.log(seen.join(","));
onerror = null;
console.log(onerror === null);
