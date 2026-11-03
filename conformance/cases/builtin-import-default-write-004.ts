// `delete` of a field of a built-in module's default export removes it
// (an ordinary object's own data property, §10.1.10): a later call
// through the object throws a TypeError
import fs from "fs";

console.log(delete fs.existsSync);
try {
  console.log("called", fs.existsSync("/"));
} catch (e) {
  console.log("threw", e instanceof TypeError);
}
