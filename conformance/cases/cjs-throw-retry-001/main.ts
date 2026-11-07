// a CommonJS module whose body throws is not cached: the next require
// evaluates the whole body again (Node's Module._load drops the failed
// module from its cache)
try {
  require("./m.cjs");
} catch (e) {
  console.log("caught", (e as Error).message);
}
const m = require("./m.cjs");
console.log("second require", m.ok, m.tries);
const m2 = require("./m.cjs");
console.log("cached", m === m2);
