import { callProbe } from "./peek.ts";
// an initializer that throws leaves the bindings after it in their dead
// zone for good, and the ones before it initialized
import("./m.ts").then(
  () => console.log("resolved"),
  (e: any) => console.log("rejected", e.message, callProbe()),
);
console.log("sync", callProbe());
