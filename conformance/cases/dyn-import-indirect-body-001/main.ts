// a module only an import() reaches runs its body when that import is
// evaluated, before the module that requested it (§16.2.1.5.3)
import { st } from "./st.ts";
console.log("start", st.v);
import("./a.ts").then(() => console.log("done", st.v));
console.log("end", st.v);
