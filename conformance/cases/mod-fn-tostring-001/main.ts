// Function.prototype.toString of functions an imported module declares
// answers that module's source text (§20.2.3.5), types erased as for
// the entry's own functions.
import { add, twice, obj, Point, load, count, label } from "./lib.ts";

function local(s: string): string {
  return s;
}

console.log(String(add));
console.log(add.toString());
console.log(String(twice));
console.log(obj.greet.toString());
console.log(String(Point));
const getter = Object.getOwnPropertyDescriptor(Point.prototype, "double")!.get!;
console.log(String(getter));
console.log(String(Point.prototype.norm));
console.log(String(load));
console.log(count.toString());
console.log(String(local));
const any: any = add;
console.log(any.toString());
console.log(label, add(1, 2), twice(4), new Point(-3).norm());
