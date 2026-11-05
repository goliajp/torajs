// process read as a value: a write through an alias and a write through
// the global name reach one argv
const p = process;
p.argv = ["x", "y"];
console.log(process.argv);
process.argv = ["a"];
console.log(process.argv, p.argv, p.argv === process.argv);
console.log(Object.keys(process).includes("argv"));
