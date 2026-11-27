// a top-level string binding initialized with a cast ternary over two built strings takes its own reference
let a = 'x' + process.argv.length;
let b = 'y' + process.argv.length;
const s: string = (process.argv.length < 99 ? a : b) as string;
const want = 'x' + process.argv.length;
a = 'q' + process.argv.length;
let junk: string[] = [];
for (let i = 0; i < 64; i++) junk.push('j' + i + process.argv.length);
function use(): boolean { return s === want; }
console.log(use(), junk.length);
