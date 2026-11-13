// the entry's own top-level `self` is a binding of the entry alone
// (§16.2.1.6): a library's free `self` is still the global object
import { isGlobal, kind, viaSelf } from "./lib.ts";
const self = { tag: "main" };
console.log(self.tag, kind(), isGlobal(), viaSelf());
