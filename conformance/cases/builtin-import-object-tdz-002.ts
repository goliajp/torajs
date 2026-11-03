// a call through an object the program builds from an imported built-in
// function, made before the object's `const` declaration ran, reads the
// binding in its temporal dead zone and throws a ReferenceError; once
// the declaration ran the same call reaches the function
import { existsSync } from "fs";

try {
  console.log("called", f());
} catch (e) {
  console.log("threw", e instanceof ReferenceError);
}
const o = { existsSync };
function f(): boolean {
  return o.existsSync("/");
}
console.log("called", f());
