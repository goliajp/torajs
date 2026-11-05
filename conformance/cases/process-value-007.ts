// typeof process is answered without the process object, and a
// stream read as a value leaves process.env.NAME on its direct read
console.log(typeof process, typeof process.argv, process.argv.length >= 1);
const out = process.stdout;
out.write("stdout through a stream value\n");
console.log(process.env.TORAJS_CONF_NO_SUCH_VAR === undefined);
