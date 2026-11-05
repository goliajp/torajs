// the same in the entry module, beside a library that does it too
import { report } from "./u.ts";
const seen: string[] = [];
let h: any = class {
  static f(): any {
    return h;
  }
};
const first = h;
h = 5;
seen.push(first.name + " " + first.f());
var w: any = class {
  static v: string = typeof w;
};
seen.push("static " + w.v + " " + w.name);
console.log(report() + "; " + seen.join(", "));
