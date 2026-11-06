// node:util's namespace object holds TextEncoder / TextDecoder where
// the program passes the namespace on as a value.
import * as util from "node:util";

function pick(m: any, name: string): any {
  return m[name];
}
console.log(typeof pick(util, "TextDecoder"), util.format("%s!", "ok"));
console.log(new (pick(util, "TextDecoder"))().decode(new Uint8Array([0x6f, 0x6b])));
