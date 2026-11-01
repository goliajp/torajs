// holder's declarations read its deferred namespace of x, and linking x
// fails: holder never evaluates, so none of them is ever called
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + m.get(),
  (e: any) => "caught " + (e instanceof SyntaxError),
);
const a = await import("./x.ts").then(
  () => "resolved",
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(b, a, "[" + log.join(",") + "]");
