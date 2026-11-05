import { fromB } from "./b.ts";
import { Tally } from "./t.ts";
const t = new Tally();
t.set("a", 2);
console.log("main", fromB, t.get("a"), t instanceof Map);
