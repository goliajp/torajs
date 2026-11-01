// x.ts asks z.ts for a name it never exports, so linking x fails; holder
// defers x, and a deferred request is linked all the same (§16.2.1.6.4)
import { log } from "./log.ts";

const a = await import("./x.ts").then(
  () => "resolved",
  (e: any) => "caught " + (e instanceof SyntaxError),
);
const b = await import("./holder.ts").then(
  (m: any) => "resolved " + typeof m.x,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(a, b, "[" + log.join(",") + "]");
