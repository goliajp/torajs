// an annotated binding whose initializer never completes throws when
// the import evaluates the candidate, rejecting that import
import("./m.ts").then(
  (m: any) => console.log("m got", m.v),
  (e: any) => console.log("m rejected", e instanceof RangeError, e.message),
);
import("./n.ts").then(
  (m: any) => console.log("n got", m.w),
  (e: any) => console.log("n rejected", e instanceof TypeError, e.message),
);
console.log("sync");
