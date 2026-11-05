// the entry waits for t, so it runs from a run function too, its class
// Z defined ahead; a class declared in a function that reads both the
// function's local and Z reads Z through Z's dead-zone guard, before
// and after the run reaches Z's declaration (§8.1.1.1 step 4)
import { report } from "./t.ts";
function h(): string {
  const s = "!";
  class X3 {
    m(): string {
      return Z.name + s;
    }
  }
  return new X3().m();
}
try {
  console.log("entry " + h());
} catch (e) {
  console.log("entry " + (e instanceof ReferenceError));
}
class Z {}
console.log(report() + ", " + h());
