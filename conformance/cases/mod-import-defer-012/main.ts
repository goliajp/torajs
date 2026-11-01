// a module an import() evaluated first: a deferred namespace of it that an
// import()-only module holds reads that evaluation, its error included
import { log } from "./log.ts";

let first: unknown;
try {
  await import("./bad.ts");
} catch (e) {
  first = e;
}
const ok: any = await import("./ok.ts");
log.push("import " + ok.v);
const holder: any = await import("./holder.ts");
let second: unknown;
try {
  holder.bad.w;
} catch (e) {
  second = e;
}
log.push("read " + holder.ok.v);
console.log((first as any).reason, first === second);
console.log(log.join(","));
