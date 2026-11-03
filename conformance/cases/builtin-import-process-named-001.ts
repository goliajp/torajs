// the named exports of node:process are the members of the process object
import { argv, cwd, env, exit, platform, stdout } from "node:process";

console.log(typeof platform, argv.length >= 1, typeof argv[0]);
console.log(platform === process.platform, argv[0] === process.argv[0]);
console.log(argv.length === process.argv.length, argv[argv.length - 1] === process.argv[process.argv.length - 1]);
console.log(cwd() === process.cwd());
console.log(env.TORAJS_CONF_NO_SUCH_VAR === undefined, env.HOME === process.env.HOME);
console.log(typeof env, typeof stdout, typeof cwd, typeof exit);
stdout.write("stdout through a named import\n");
exit(0);
console.log("not reached");
