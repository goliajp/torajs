// a destructuring declaration at the top level binds its names next to
// the members a namespace import of node:process brings: `env` here is
// the program's own binding, and the namespace's `env` stays reachable
import * as ns from "node:process";
const { env } = ns;
const { platform, argv: [exe] } = process;
console.log(typeof env, env === ns.env, env === process.env);
console.log(platform === ns.platform, exe === ns.argv[0]);
console.log(env.TORAJS_CONF_NO_SUCH_VAR === undefined);
