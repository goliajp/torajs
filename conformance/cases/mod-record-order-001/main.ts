// module bodies run in post-order of a depth-first walk of the import
// graph: each dependency before its importer, siblings in source order,
// and a cycle member first reached through its partner runs before it
import "./a.ts";
import "./b.ts";
console.log("main");
