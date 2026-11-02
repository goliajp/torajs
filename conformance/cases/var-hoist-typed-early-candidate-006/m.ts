// §16.2.1.6.4, §10.4.6.8 — a module only import() reaches: vars without
// an initializer read undefined through the namespace before a function
// writes them, and the written values after
import * as self from "./m.ts";
console.log("m", self.s, self.o, typeof self.s);
export var s: string;
export var o: { k: number };
export function put(): void {
  s = "w";
  o = { k: 1 };
}
