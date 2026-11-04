// a write to env through process read as a value reads back from
// process.env.NAME: through an alias, a destructured env, and the
// default of the namespace object of node:process
import * as ns from "node:process";

const p = process;
p.env.TORAJS_CONF_A = "1";
console.log(process.env.TORAJS_CONF_A);
const { env: penv } = process;
penv.TORAJS_CONF_B = "2";
console.log(process.env.TORAJS_CONF_B);
ns.default.env.TORAJS_CONF_C = "3";
console.log(process.env.TORAJS_CONF_C);
process.env.TORAJS_CONF_D = "4";
console.log(p.env.TORAJS_CONF_D, penv.TORAJS_CONF_D, ns.default.env.TORAJS_CONF_D);
delete p.env.TORAJS_CONF_A;
console.log("TORAJS_CONF_A" in process.env, process.env.TORAJS_CONF_A === undefined);
delete process.env.TORAJS_CONF_B;
console.log("TORAJS_CONF_B" in p.env, "TORAJS_CONF_B" in penv);
