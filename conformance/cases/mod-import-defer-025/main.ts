// one graph defers x, whose link fails; the other defers y, which links
// and throws once it evaluates: the first import() rejects with the
// link's SyntaxError, the second resolves and each read rethrows y's error
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + typeof m.x,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
const m2: any = await import("./holder2.ts");
let r = "";
try {
  r = "read " + m2.get();
} catch (e: any) {
  r = "threw " + e.message;
}
let again = "";
try {
  again = "read " + m2.get();
} catch (e: any) {
  again = "threw " + e.message;
}
console.log(b, r, again, "[" + log.join(",") + "]");
