// a module re-exports the deferred namespace it imported: the importer
// reads the same deferred object, and the leaf still waits for a read
import { inner } from "./mid.ts";
import defer * as direct from "./leaf.ts";

console.log("main", inner === direct);
console.log(inner.x);
console.log(direct.x);
