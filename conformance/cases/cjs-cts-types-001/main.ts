// a `.cts` file is CommonJS whatever it holds; the import and export
// declarations that name types only erase with the types (Node's type
// stripping), so requiring the file runs its code. A clause whose
// names are each marked `type` is stripped to an empty clause, which
// stays the SyntaxError an import or export is in a CommonJS file, as
// one that names a value does (cjs-require-syntax-001). The expected
// output is Node 26.13's: Bun 1.4.4 reads a `.cts` file that holds any
// export declaration as an ES module, where `module` is not defined,
// and runs `import { type T2 } from`
const m: any = require("./t.cts");
console.log(m.i, m.u);
try {
  require("./im.cts");
} catch (e) {
  console.log("im", e.name, e.message);
}
try {
  require("./ex.cts");
} catch (e) {
  console.log("ex", e.name, e.message);
}
