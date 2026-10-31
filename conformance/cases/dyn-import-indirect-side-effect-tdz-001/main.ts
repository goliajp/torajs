// a lexical declaration after a body statement of a module below an
// import() target is still in its dead zone when that statement runs
import("./a.ts").then(() => console.log("done"));
