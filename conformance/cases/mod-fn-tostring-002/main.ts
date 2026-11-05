// A function re-exported through an intermediate module, or reached by
// import(), answers the text of the module that declares it (§20.2.3.5).
import { inner, arrow, Crate, midOwn } from "./mid.ts";

console.log(String(inner));
console.log(arrow.toString());
console.log(String(Crate));
console.log(String(midOwn));
console.log(inner("a"), arrow(3), new Crate(2).v, midOwn());

const m = await import("./dyn.ts");
console.log(String(m.late));
console.log(m.lateArrow.toString());
console.log(m.late(2), await m.lateArrow("x"));
