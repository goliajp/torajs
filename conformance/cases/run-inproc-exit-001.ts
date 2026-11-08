// a program that exits with 0 through process.exit while its last
// line has no newline yet: the buffered bytes still reach stdout
console.log("first");
process.stdout.write("pending, no newline");
process.exit(0);
console.log("never");
