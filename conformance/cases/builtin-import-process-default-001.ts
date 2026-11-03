// the default export of node:process is the process object itself
import process from "node:process";

console.log(typeof process, typeof process.env, typeof process.stdout);
const platform = process.platform;
console.log(typeof platform, platform.length > 0);
console.log(process.argv.length >= 1, typeof process.argv[0]);
console.log(typeof process.cwd(), process.cwd().length > 0);
console.log(process.env.TORAJS_CONF_NO_SUCH_VAR === undefined);
process.stdout.write("stdout through the default export\n");
