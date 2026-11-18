// An event emitter built by a factory: its listener table is an object
// member that a holder the checker sees as `any` replaces, while
// methods and the arrows they returned earlier read and write it
// through `this` — before, during and after the replacement.
const make = () => ({
  events: {},
  on(k: string, cb: () => number) {
    (this.events[k] ||= []).push(cb);
    return () => {
      this.events[k] = this.events[k]?.filter((i: () => number) => cb !== i);
    };
  },
  reader(k: string) {
    return () => this.events[k];
  },
  get(k: string) {
    return this.events[k];
  },
  count(k: string) {
    return (this.events[k] || []).length;
  },
  during(swap: () => void) {
    swap();
    return Object.keys(this.events).join(",");
  },
});
const o = make();
const un = o.on("a", () => 1);
const read = o.reader("a");
o.events = {};
un();
console.log(o.events["a"], read(), o.get("a"));
const p = make();
p.on("b", () => 2);
const q = make();
q.events = p.events;
console.log(q.count("b"), q.get("b") === p.get("b"));
q.on("b", () => 3);
console.log(p.count("b"), q.count("b"));
const late = make();
const lateRead = late.reader("z");
late.events = { z: [1, 2] };
console.log(JSON.stringify(lateRead()));
const mid = make();
console.log(mid.during(() => {
  mid.events = { x: [], y: [] };
}));
let replaced = 0;
const many = make();
for (let i = 0; i < 3; i++) {
  many.events = { n: [i] };
  replaced += many.count("n");
}
console.log(replaced, JSON.stringify(many.get("n")));
