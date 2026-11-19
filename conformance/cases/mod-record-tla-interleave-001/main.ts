// two sibling modules with top-level await start in the same synchronous
// pass and resume as their own awaits settle; a synchronous sibling with
// no async dependency runs in that first pass, before either resumes;
// the importer runs after all three
import "./a.ts";
import "./b.ts";
import "./s.ts";
console.log("main");
