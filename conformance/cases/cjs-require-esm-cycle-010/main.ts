// a CommonJS module requires an ES module holding a top-level await
// that only an import() of main reaches: the require throws
// ERR_REQUIRE_ASYNC_MODULE, and the import() evaluates it.
// main.expected is Node 26.13's output
import "./c.cjs";
const ns = await import("./e.mjs");
console.log("main", ns.v);
