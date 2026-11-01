// c shares only log.ts with holder and names x through an import() of
// its own, which is no request of c's graph: c links and evaluates while
// holder, whose deferred x fails to link, rejects
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + typeof m.x,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
const c = await import("./c.ts").then(
  (m: any) => "resolved " + m.v + " " + typeof m.later,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(b, c, "[" + log.join(",") + "]");
