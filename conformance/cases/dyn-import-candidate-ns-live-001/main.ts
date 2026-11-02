// a namespace field over a binding the import initializes reads it
// live: a write through the module's own function shows through it
import("./c.ts").then((ns: any) => {
  ns.inc();
  console.log(ns.n);
});
