// node:util re-exports the global TextEncoder / TextDecoder.
import { TextDecoder, TextEncoder } from "node:util";
import util from "node:util";

const bytes = new TextEncoder().encode("café");
console.log(bytes);
console.log(new TextDecoder().decode(bytes));
console.log(TextEncoder.name, TextDecoder.name);
console.log(util.TextEncoder === TextEncoder, util.TextDecoder === TextDecoder);
console.log(new util.TextDecoder("utf8").decode(new util.TextEncoder().encode("ok")));
