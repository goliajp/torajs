// a namespace object lists the import bindings its module exports
import { log } from "./log.ts";
import * as lib from "./lib.ts";
const dep = "own";
console.log(Object.keys(lib).join(","));
console.log(lib.foo, lib.double(4), lib.dep.foo, lib.again === lib.dep, dep);
console.log(log.join(","));
console.log(lib.default[Symbol.toStringTag]);
console.log(log.join(","));
console.log(lib.default.bar, log.join(","));
