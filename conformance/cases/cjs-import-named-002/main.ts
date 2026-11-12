// exit-code: 1
// a named import of a name the CommonJS module's exports lack is a
// SyntaxError, and the program ends with it (Node: "Named export ... not
// found"; Bun: "Export named ... not found"). Bun and Node throw it
// while linking, before any module body runs; tr throws it once the
// CommonJS module has evaluated, before any module after it, so this
// case keeps every body before that point silent
import { a, zz } from "./obj.cjs";
console.log("main body", a, zz);
