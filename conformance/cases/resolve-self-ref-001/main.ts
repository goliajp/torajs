// A package imports itself by its own name through its "exports",
// ahead of a node_modules package of the same name.
import { w as a } from "selfpkg";
import { w as b } from "selfpkg/extra";
console.log(a, b);
