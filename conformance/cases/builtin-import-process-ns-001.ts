// the namespace object of node:process carries its named exports and the
// process object as its default (§10.4.6: each property is the export
// binding itself)
import * as proc from "node:process";

console.log(typeof proc.platform, proc.argv.length >= 1);
console.log(typeof proc.default, typeof proc.env, typeof proc.stdout);
console.log(proc.platform === process.platform, proc.argv[0] === process.argv[0]);
console.log(proc.default.platform === process.platform);
console.log(proc.cwd() === proc.default.cwd());
console.log(proc.env.TORAJS_CONF_NO_SUCH_VAR === undefined, proc.env.HOME === process.env.HOME);
proc.stdout.write("stdout through the namespace\n");
proc.default.stdout.write("stdout through the namespace default\n");
