// A `flags` getter on `RegExp.prototype` that answers `g`: @@match
// reads it and takes the global path (a subject with no match returns
// null at once).

const re = /a/;
let reads = 0;
Object.defineProperty(RegExp.prototype, "flags", {
  get() {
    reads = reads + 1;
    return "g";
  },
  configurable: true,
});

function run(s: string): void {
  const m = s.match(re);
  if (m !== null) {
    console.log(m.length, m.index, m[0]);
  } else {
    console.log("miss");
  }
}

run("xyz");
console.log("flags reads", reads > 0);
