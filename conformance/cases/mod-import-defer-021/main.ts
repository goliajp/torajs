// holder defers x, and x asks z for a name z never exports: linking
// holder links x too (§16.2.1.6.4), though no import() names x itself
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + typeof m.x,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(b, "[" + log.join(",") + "]");
