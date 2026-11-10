// a CommonJS module sees __filename, the absolute path of its file,
// and __dirname, that file's directory, in its body and in the
// functions it declares; a module that assigns one or declares its own
// changes nothing another module sees
const a = require("./lib/a.cjs");
const b = require("./lib/sub/b.cjs");
const w = require("./lib/w.cjs");
console.log(a.base, a.dirOk, a.abs, a.types);
console.log(b.base, b.parent, b.same, a.dir === b.up);
console.log(w.written, w.own, w.later());
console.log(a.base, a.again());
