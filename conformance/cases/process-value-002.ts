// process.env read as a value is one object: what is written through
// it, or through process.env.NAME, reads back from either, as a string
function kind(o: any): string {
  return typeof o;
}
const e = process.env;
console.log(kind(process.env));
console.log(e.HOME === process.env.HOME);
console.log(e.TORAJS_CONF_NO_SUCH_VAR === undefined);
console.log("HOME" in process.env, "TORAJS_CONF_NO_SUCH_VAR" in process.env);
console.log(Object.keys(process.env).includes("HOME"));
console.log(process.env === process.env);
process.env.TORAJS_CONF_X = "1";
console.log(process.env.TORAJS_CONF_X, e.TORAJS_CONF_X);
delete process.env.TORAJS_CONF_X;
console.log("TORAJS_CONF_X" in process.env, process.env.TORAJS_CONF_X === undefined);
e.TORAJS_CONF_Y = "y";
console.log(process.env.TORAJS_CONF_Y);
(process.env as any).TORAJS_CONF_N = 1;
console.log(process.env.TORAJS_CONF_N, typeof e.TORAJS_CONF_N);
