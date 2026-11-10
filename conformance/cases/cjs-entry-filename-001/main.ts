// the entry sees __filename, the absolute path of its own file, and
// __dirname, that file's directory, in its body and in its functions;
// a parameter of that name is the parameter, and a module the entry
// requires sees its own
function base(p: string): string {
  return p.slice(p.lastIndexOf("/") + 1);
}
console.log(base(__filename), typeof __filename, typeof __dirname);
console.log(__dirname === __filename.slice(0, __filename.lastIndexOf("/")), __filename.startsWith("/"));
function own(__filename: string): string {
  return __filename;
}
const later = () => base(__dirname);
console.log(own("param"), later() === base(__dirname));
const m = require("./lib/m.cjs");
console.log(m.dir === __dirname + "/lib", base(m.file));
console.log(require(__dirname + "/lib/m.cjs") === m);
