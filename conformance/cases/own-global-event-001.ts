// A module's own Event class leaves the built-in Event on the global
// object, whose instances a built-in EventTarget dispatches.
class Event {
  mine = 1;
}
const G: any = globalThis.Event;
const t = new EventTarget();
let seen = false;
t.addEventListener("x", (e: any) => {
  seen = e instanceof G;
});
t.dispatchEvent(new G("x"));
console.log(typeof G, G === (Event as any), seen, G.name);
