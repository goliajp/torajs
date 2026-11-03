// a method call through the namespace object of a built-in module calls
// the module's function (§10.4.6: the namespace's property is the export
// binding itself)
import * as fs from "fs";

const p = "/tmp/torajs_conf_builtin_import_ns_call_001.txt";
fs.writeFileSync(p, "hello");
fs.appendFileSync(p, " world");
console.log(fs.existsSync(p));
console.log(fs.readFileSync(p, "utf8"));
fs.unlinkSync(p);
console.log(fs.existsSync(p));
