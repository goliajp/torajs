// holder requests w, whose own import of nope does not resolve: linking
// holder fails, so w's body, which reads nope, never runs; c requests u,
// which links, and u's body runs below c's
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + m.get(),
  (e: any) => "caught " + (e instanceof SyntaxError),
);
const c = await import("./c.ts").then(
  (m: any) => "resolved " + m.v(),
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(b, c, "[" + log.join(",") + "]");
