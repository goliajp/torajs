// process read as a value is the process object: it can be passed on,
// compared and enumerated, and its members read through it
function kind(o: any): string {
  return typeof o;
}
function argc(o: any): boolean {
  return o.argv.length >= 1;
}
console.log(typeof process);
console.log(kind(process), argc(process));
console.log(process === process);
console.log(Object.keys(process).includes("argv"));
console.log(typeof process.env, typeof process.stdout, typeof process.stderr, typeof process.stdin);
const proc = process;
console.log(proc.platform === process.platform, proc.argv.length === process.argv.length);
