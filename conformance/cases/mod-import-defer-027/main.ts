// holder defers x, whose own import of nope does not resolve, and no
// import() names x: linking holder links x too (§16.2.1.6.4) and fails,
// so x's body, which reads nope, never runs
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + typeof m.x,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(b, "[" + log.join(",") + "]");
