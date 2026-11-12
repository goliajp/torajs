// ms@2.1.3 from npm, as published: a CommonJS package without a
// "use strict" directive, so the entry is a .cts file (sloppy code),
// required by its bare name from a module next to its node_modules
const ms = require("./cjs-pkg-ms-001-lib/main.cjs");
for (const v of ["2 days", "1d", "10h", "2.5 hrs", "2h", "1m", "5s", "1y", "100", "-3 days", "-200", "1 week", ".5ms", "1 fortnight"]) {
  console.log(v, ms(v));
}
for (const n of [60000, 2 * 60000, -3 * 60000, 3600000, 86400000, 1500, 999, 0, -1]) {
  console.log(n, ms(n), ms(n, { long: true }));
}
for (const bad of ["", NaN, Infinity, {}]) {
  try {
    ms(bad);
  } catch (e) {
    console.log("threw", (e as Error).message);
  }
}
console.log(ms("x".repeat(101)));
