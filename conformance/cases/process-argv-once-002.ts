// the program reads process.argv once, through an index on the
// operand of `??` that is always evaluated
const s: string = process.argv[1] ?? "none";
console.log(typeof s, s.length > 0);
