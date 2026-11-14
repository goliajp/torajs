// addEventListener / removeEventListener / dispatchEvent on the global
// object (WinterTC Minimum Common API §6: the global object should be
// an EventTarget) serve any event, not only the error ones.
const log: string[] = [];
const f = (e: Event) => {
  log.push("f " + e.type);
};
addEventListener("ping", f);
addEventListener(
  "ping",
  (e: Event) => {
    log.push("g " + e.type);
    e.preventDefault();
  },
  { once: true },
);
console.log(dispatchEvent(new Event("ping", { cancelable: true })));
console.log(dispatchEvent(new Event("ping", { cancelable: true })));
removeEventListener("ping", f);
console.log(dispatchEvent(new Event("ping")));
console.log(log.join(","));
console.log(typeof addEventListener, typeof removeEventListener, typeof dispatchEvent);
