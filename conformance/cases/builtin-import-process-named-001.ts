// the named exports of node:process are the members of the process object
import { argv, cwd, env, exit, platform, stdout } from "node:process";

console.log(typeof platform, argv.length >= 1, typeof argv[0]);
console.log(cwd() === process.cwd());
console.log(env.TORAJS_CONF_NO_SUCH_VAR === undefined, typeof env.PATH);
stdout.write("stdout through a named import\n");
exit(0);
console.log("not reached");
