// the default export is an ordinary object, not a constructor: `new`
// on it throws a TypeError at run time
import fs from "fs";

try {
  new (fs as any)();
  console.log("constructed");
} catch (e) {
  console.log("threw", e instanceof TypeError);
}
