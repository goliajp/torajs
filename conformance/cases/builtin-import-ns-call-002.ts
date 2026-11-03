// the namespace object of a built-in module under a name of the
// program's choosing: a method call through it calls the module's
// function
import * as myfs from "fs";

const p = "/tmp/torajs_conf_builtin_import_ns_call_002.txt";
myfs.writeFileSync(p, "hello");
myfs.appendFileSync(p, " world");
console.log(myfs.existsSync(p));
console.log(myfs.readFileSync(p, "utf8"));
myfs.unlinkSync(p);
console.log(myfs.existsSync(p));
