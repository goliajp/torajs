// EventTarget dispatch (DOM Standard §2.7, §2.9, §2.10) on a target
// with no parent: capture listeners run before the others, all at
// AT_TARGET with target and currentTarget the target; the phase and
// currentTarget reset after the dispatch; dispatchEvent answers
// !defaultPrevented; (type, callback, capture) is one listener.
const t = new EventTarget();
const log: string[] = [];
const seen = (ev: Event): string =>
  ev.type + " phase=" + ev.eventPhase + " target=" + (ev.target === t) + " current=" + (ev.currentTarget === t);
t.addEventListener("x", (ev: Event) => log.push("bubble1 " + seen(ev)));
t.addEventListener("x", (ev: Event) => log.push("capture1 " + seen(ev)), true);
t.addEventListener("x", (ev: Event) => log.push("bubble2"));
t.addEventListener("x", (ev: Event) => log.push("capture2"), { capture: true });
t.addEventListener("y", () => log.push("other type"));
const e = new Event("x");
console.log("returns", t.dispatchEvent(e));
console.log(log.join("\n"));
console.log("after", e.eventPhase, e.currentTarget, e.target === t, e.composedPath().length);

// the same (type, callback, capture) registers once
const dup: string[] = [];
const f = () => dup.push("f");
t.addEventListener("d", f);
t.addEventListener("d", f);
t.addEventListener("d", f, false);
t.addEventListener("d", f, { capture: false, once: true });
t.addEventListener("d", f, true);
t.dispatchEvent(new Event("d"));
console.log("dedup", dup.length);
t.removeEventListener("d", f, true);
t.dispatchEvent(new Event("d"));
console.log("after remove capture", dup.length);
t.removeEventListener("d", f, { capture: true });
t.removeEventListener("d", f);
t.dispatchEvent(new Event("d"));
console.log("after remove", dup.length);

// a function listener's this is the target
const self: boolean[] = [];
t.addEventListener("this", function (this: any) {
  self.push(this === t);
});
t.dispatchEvent(new Event("this"));
console.log("this is target", self.join(","));

// an object with handleEvent; its this is the object
const handler = {
  count: 0,
  handleEvent(ev: Event) {
    this.count++;
    console.log("handleEvent", ev.type, this.count);
  },
};
t.addEventListener("h", handler);
t.addEventListener("h", handler);
t.dispatchEvent(new Event("h"));
t.dispatchEvent(new Event("h"));

// null as the callback registers nothing
t.addEventListener("n", null);
console.log("null callback", t.dispatchEvent(new Event("n")));

// preventDefault: honored on a cancelable event, ignored in a passive listener
const p = new EventTarget();
p.addEventListener("c", (ev: Event) => {
  ev.preventDefault();
  console.log("passive listener sees", ev.defaultPrevented);
}, { passive: true });
p.addEventListener("c", (ev: Event) => console.log("next listener sees", ev.defaultPrevented));
console.log("passive returns", p.dispatchEvent(new Event("c", { cancelable: true })));
const q = new EventTarget();
q.addEventListener("c", (ev: Event) => ev.preventDefault());
console.log("cancelable returns", q.dispatchEvent(new Event("c", { cancelable: true })));
console.log("not cancelable returns", q.dispatchEvent(new Event("c")));
