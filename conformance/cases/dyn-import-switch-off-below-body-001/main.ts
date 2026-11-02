// only the import() reaches u, below its target c; u's exported const
// keeps every body from waiting for the import, and u's body still
// runs, before c's
import { st } from "./st.ts";
import { log } from "./log.ts";

const r = await import("./c.ts").then(
  (m: any) => "resolved " + m.v,
  (e: any) => "caught " + e,
);
console.log(r, st.v, "[" + log.join(",") + "]");
