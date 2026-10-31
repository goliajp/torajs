// a module the entry imports for its side effects and also through
// import() evaluates once
import "./a.ts";
import("./a.ts").then(() => console.log("done"));
