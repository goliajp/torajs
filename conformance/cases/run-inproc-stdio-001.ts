// stdout and stderr written alternately, with and without trailing
// newlines; stdout holds every stdout byte in order
console.log("out 1");
console.error("err 1");
process.stdout.write("out 2 ");
process.stderr.write("err 2\n");
process.stdout.write("continued\n");
console.error("err 3");
console.log("out 3");
process.stdout.write("last, no newline");
