// a for-of or for-in head and a destructuring assignment write
// __filename / __dirname, in a module and in a .cts entry alike: what is
// read afterwards is the value written, whatever its type
const m = require("./cjs-filename-write-001-lib/m.cjs");
console.log(m.a, m.b, m.c, m.d);
for (__filename of [3, 4] as any) {
}
console.log(typeof __filename, __filename);
[__dirname] = [true] as any;
console.log(typeof __dirname, __dirname);
({ k: __filename } = { k: "from object" } as any);
console.log(__filename);
