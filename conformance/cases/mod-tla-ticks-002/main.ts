// as mod-tla-ticks-001, with t awaiting two resolved promises: each
// await takes one tick (§27.7.5.3 Await), so p and main run after s's
// third reaction
import "./s.ts";
import "./p.ts";
console.log("main body");
