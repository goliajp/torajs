// A top-level object literal with accessors, read and written from
// named functions (the binding is a module global, not main-local).
const base = 3;
let seen = 0;
const plain = { get v() { return base + 1; } };
const counter = {
  n: 1,
  get double() { return this.n * 2; },
  set double(x: number) { this.n = x / 2; },
  bump() { this.n++; return this.n; },
};
const onlySet = {
  set sink(x: number) { seen += x; },
};
let swap = { tag: "a", get label() { return "<" + this.tag + ">"; } };
const derived = counter.double;

function readPlain(): number { return plain.v; }
function readCounter() { return counter.double; }
function writeCounter(x: number) { counter.double = x; }
function feed(x: number) { onlySet.sink = x; }
function relabel(t: string) { swap = { tag: t, get label() { return "[" + this.tag + "]"; } }; }
function label() { return swap.label; }
function readDerived() { return derived; }

console.log(readPlain(), readCounter(), readDerived());
writeCounter(10);
console.log(counter.n, readCounter(), counter.bump(), readCounter());
feed(4);
feed(5);
console.log(seen);
console.log(label());
relabel("b");
console.log(label(), swap.tag);
