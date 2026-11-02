// a module only an import() reaches reads its own namespace in its
// body: the object exists before the body runs, every export is a key,
// and a binding already written reads its value
import { log } from "./log.ts";

const ns: any = await import("./c.ts");
console.log(log.join(","), ns.n, ns.f());
