// holder imports w from x, which resolves, but x's own indirect export of
// nope does not: linking holder links x, and fails (§16.2.1.6.4 step 9)
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + m.hw,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(b, "[" + log.join(",") + "]");
