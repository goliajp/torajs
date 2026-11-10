// navigator.userAgent (WinterTC Minimum Common API; HTML NavigatorID):
// a string of the `<runtime>/<version>` shape, read through the bare
// name and through the global object. The runtime's own name and
// version differ between runtimes, so only the shape is printed. The
// tag is WebIDL's `[object Navigator]` (bun agrees; Node 27 answers
// `[object Object]`).
const ua = navigator.userAgent;
console.log(typeof navigator, typeof ua, ua.length > 0);
console.log(/^[A-Za-z.]+\/[0-9]/.test(ua), ua.indexOf("/") > 0);
console.log(ua.startsWith(ua.slice(0, ua.indexOf("/") + 1)));
console.log(typeof globalThis.navigator, globalThis.navigator.userAgent === ua);
console.log("navigator" in globalThis);
console.log(Object.prototype.toString.call(navigator));
