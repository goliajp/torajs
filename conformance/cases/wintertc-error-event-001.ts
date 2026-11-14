// ErrorEvent (HTML §8.1.7.3): an Event whose message / filename / lineno /
// colno / error return what the init gave (defaults "", "", 0, 0, null),
// unsigned long members converting as ToUint32, dispatched like any event.
const e = new ErrorEvent("error");
console.log(e.type, JSON.stringify(e.message), JSON.stringify(e.filename), e.lineno, e.colno, e.error, String(e), e instanceof Event);
const err = new Error("boom");
const f = new ErrorEvent("error", { message: "m", filename: "f.js", lineno: 3, colno: 4, error: err, cancelable: true });
console.log(f.message, f.filename, f.lineno, f.colno, f.error === err, f.cancelable, Object.prototype.toString.call(f));
const t = new EventTarget();
t.addEventListener("error", (ev) => console.log("got", (ev as ErrorEvent).message));
t.dispatchEvent(new ErrorEvent("error", { message: "dispatched" }));
console.log(typeof ErrorEvent, ErrorEvent.name);
const g = new ErrorEvent("e", { lineno: 2.9, colno: -1 });
console.log(g.lineno, g.colno);
