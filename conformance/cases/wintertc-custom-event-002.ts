// CustomEvent next to the abort classes, through the global object, and
// a listener removed by its signal: the injected classes share one
// Event and EventTarget.
const c = new AbortController();
const t = new EventTarget();
const seen: string[] = [];
t.addEventListener("job", (ev) => seen.push(String((ev as CustomEvent).detail)), { signal: c.signal });
t.dispatchEvent(new globalThis.CustomEvent("job", { detail: 1 }));
c.abort();
t.dispatchEvent(new CustomEvent("job", { detail: 2 }));
console.log(seen.join(","), c.signal.aborted);
const E = CustomEvent;
const e = new E("k", { detail: { deep: [1] } });
console.log(e.detail.deep[0], e instanceof Event, Object.getPrototypeOf(CustomEvent.prototype) === Event.prototype);
