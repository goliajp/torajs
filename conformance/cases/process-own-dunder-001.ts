// the program's own top-level names that the process object would also
// use stay the program's
const __process_argv = "mine";
const __process_value = 1;
const __process_env = { HOME: "h" };
class __Process {
  k = 2;
}
console.log(__process_argv, __process_value, __process_env.HOME, new __Process().k);
console.log(Array.isArray(process.argv), process.argv === process.argv);
const p = process;
console.log(typeof p, p.argv === process.argv, typeof p.env);
