// The global classes are the ones node:util's default export holds,
// and globalThis has them.
import util from "node:util";

console.log(util.TextEncoder === TextEncoder, util.TextDecoder === TextDecoder);
console.log(new util.TextEncoder() instanceof TextEncoder);
console.log(globalThis.TextDecoder === TextDecoder, "TextEncoder" in globalThis);
const g: any = globalThis;
console.log(new g.TextDecoder().decode(new TextEncoder().encode("xé")));
