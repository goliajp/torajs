// a method call through the default export of a built-in module (the
// module object node:fs exports as its default) calls the module's
// function
import fs from "fs";

const p = "/tmp/torajs_conf_builtin_import_default_call_001.txt";
fs.writeFileSync(p, "hello");
fs.appendFileSync(p, " world");
console.log(fs.existsSync(p));
console.log(fs.readFileSync(p, "utf8"));
fs.unlinkSync(p);
console.log(fs.existsSync(p));
