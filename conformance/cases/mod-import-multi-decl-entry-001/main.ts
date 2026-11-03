// the entry's exported multi-name and destructuring declarations, read
// back by a module it imports and through its own namespace
import * as self from "./main.ts";
import { f } from "./lib.ts";
export let a = 1, b = 2;
export const [c, d] = [3, 4];
export const { e } = { e: 5 };
console.log(f());
console.log(self.a, self.b, self.c, self.d, self.e);
console.log(Object.keys(self).sort().join(","));
