// a module an import() target imports by name, and that a later
// import() target re-exports with export *, runs its body once
import("./a.ts").then(() => import("./c.ts")).then(() => console.log("done"));
