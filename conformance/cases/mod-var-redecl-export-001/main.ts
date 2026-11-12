// a `var` the module declared before exports the name when a later
// declaration of it is the exported one (§16.2.3 ExportedBindings take
// every VarDeclaration of an `export var`); the binding is the one
// the first declaration made, which the exported one assigns
import { a, b, c, d } from "./lib.ts";
import * as ns from "./lib.ts";
console.log(a, b, c, d);
console.log(Object.keys(ns).join(","));
