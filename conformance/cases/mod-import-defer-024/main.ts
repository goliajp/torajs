// two modules defer the same x, whose link fails: the link of each
// fails with it
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + typeof m.x,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
const b2 = await import("./holder2.ts").then(
  (m: any) => "resolved " + m.get(),
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(b, b2, "[" + log.join(",") + "]");
