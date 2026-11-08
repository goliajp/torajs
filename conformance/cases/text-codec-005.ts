// node:util's default export holds TextEncoder / TextDecoder where the
// program reaches them only through a computed key or by enumerating
// the object.
import util from "node:util";

const k = "Text" + "Encoder";
const u: any = util;
console.log(typeof u[k], Object.keys(util).includes("TextDecoder"));
console.log(new u[k]().encode("ab"), util.format("%d", 3));
