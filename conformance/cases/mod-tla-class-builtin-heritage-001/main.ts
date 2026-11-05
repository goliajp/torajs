// s has no asynchronous dependency, so it runs while t waits at its
// await (§16.2.1.5.3.1), even though t declares classes
import { Counts, Bad } from "./t.ts";
import "./s.ts";
const c = new Counts();
console.log("main", c.bump("x"), c instanceof Map);
try {
  throw new Bad("no");
} catch (e) {
  console.log(e instanceof Bad, e instanceof TypeError, e instanceof Error, (e as Error).name, (e as Error).message);
}
