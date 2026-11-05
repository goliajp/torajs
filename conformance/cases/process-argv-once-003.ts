// two reads answer one array, and a push through one is seen by the other
const a = process.argv;
console.log(a === process.argv);
process.argv.push("x");
console.log(a[a.length - 1], a.length === process.argv.length);
