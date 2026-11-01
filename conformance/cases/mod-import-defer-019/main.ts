// the same graph with the holder requested first: its walk reaches x.ts
// through the deferred request, and import("./x.ts") repeats that walk
import { log } from "./log.ts";

const b = await import("./holder.ts").then(
  (m: any) => "resolved " + typeof m.x,
  (e: any) => "caught " + (e instanceof SyntaxError),
);
const a = await import("./x.ts").then(
  () => "resolved",
  (e: any) => "caught " + (e instanceof SyntaxError),
);
console.log(a, b, "[" + log.join(",") + "]");
