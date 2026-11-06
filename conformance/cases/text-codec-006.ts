// node:util's TextEncoder / TextDecoder imported under other names,
// and a subclass of one.
import { TextDecoder as TD, TextEncoder as TE } from "node:util";

class Loud extends TD {
  decode(input?: any): string {
    return super.decode(input).toUpperCase();
  }
}
console.log(new TE().encode("é"), TE.name, TD.name);
console.log(new Loud().decode(new Uint8Array([104, 105])));
