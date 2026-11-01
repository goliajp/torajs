// a module the entry imports statically and an import() target also
// requests: its body ran at program start and does not run again
import { s } from "./s.ts";
console.log("main", s);
import("./a.ts").then(() => console.log("done"));
