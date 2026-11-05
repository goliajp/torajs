// a write to process.argv replaces the array every later read answers
const n = process.argv.length;
process.argv = ["a", "b"];
console.log(process.argv, n >= 1);
process.argv.push("c");
console.log(process.argv.length, process.argv[2]);
function args(): string[] {
  return process.argv;
}
console.log(args() === process.argv, args().join(""));
