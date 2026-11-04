// process.stdout read as a value is a stream object whose write is the
// same write
const out = process.stdout;
out.write("stdout through a stream value\n");
console.log(process.stdout === process.stdout, process.stderr === process.stderr);
console.log(typeof out.write, typeof process.stderr.write);
function through(s: any): void {
  s.write("stdout through an any receiver\n");
}
through(process.stdout);
process.stdout.write("stdout through the member call\n");
