// a library's own top-level `self` is a binding of that module alone
// (§16.2.1.6): the entry's free `self` is still the global object
import { libSelf, other } from "./lib.ts";
console.log(typeof self, self === globalThis, libSelf(), other.self);
console.log(typeof self.setTimeout, self.Math.max(1, 2));
const g = self;
console.log(g === globalThis);
