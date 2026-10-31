// two import() targets request the same module: its body runs once,
// for whichever import is evaluated first
import { st } from "./st.ts";
console.log("start", st.n);
import("./a.ts")
  .then(() => import("./b.ts"))
  .then(() => console.log("done", st.n));
