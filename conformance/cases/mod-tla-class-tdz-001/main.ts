// the entry waits for t, so it runs from a run function too: its own
// class is in its dead zone before the declaration as well. bun reads
// every class here before its declaration without a ReferenceError; the
// expected output follows §8.1.1.1 step 4 (node agrees)
import { report } from "./t.ts";
try {
  console.log("entry " + typeof new M());
} catch (e) {
  console.log("entry", e instanceof ReferenceError);
}
class M {}
console.log(report());
console.log("entry after", new M() instanceof M);
