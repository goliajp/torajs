// unhandledrejection at the global object (HTML §8.1.4.7 unhandled
// promise rejections, WinterTC Minimum Common API §6): a rejection still
// unhandled fires a trusted, cancelable PromiseRejectionEvent, first at
// `onunhandledrejection` (set before any listener was added), then at
// the listeners. A canceled one is not reported, so the run ends with 0.
// bun 1.4.4 has no `onunhandledrejection` global (reading it is a
// ReferenceError), so the expected output is
// written from the spec.
console.log(typeof onunhandledrejection, onunhandledrejection, onrejectionhandled);
const p = Promise.reject(new Error("nobody"));
onunhandledrejection = (e: any) => {
  console.log("handler", e.type, e instanceof PromiseRejectionEvent, e.promise === p);
  console.log("fields", e.reason.message, e.cancelable, e.isTrusted);
};
addEventListener("unhandledrejection", (e: any) => {
  console.log("listener", e.defaultPrevented);
  e.preventDefault();
});
const q = Promise.reject(1);
q.catch(() => console.log("caught"));
console.log("end of script");
