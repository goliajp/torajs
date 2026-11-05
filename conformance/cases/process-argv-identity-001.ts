// process.argv is one array: every read answers the same object, and a
// change through one read is seen by the next
console.log(process.argv === process.argv);
const a = process.argv;
console.log(a === process.argv, Array.isArray(a));
const n = process.argv.length;
a.push("extra");
console.log(process.argv.length === n + 1, process.argv[n]);
function argvOf(): string[] {
  return process.argv;
}
console.log(argvOf() === a);
