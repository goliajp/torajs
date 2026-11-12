// a CommonJS module that an ES module imports requires that ES module
// while it evaluates (ESM -> CJS -> the same ESM): Node throws
// ERR_REQUIRE_CYCLE_MODULE at the require, and the importer goes on
// once the CommonJS module caught it. Bun answers the namespace
// instead, its bindings not yet initialized
import { v } from "./e.mjs";
console.log("main", v);
