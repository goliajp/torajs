// with no arguments after the file, process.argv holds the two
// leading slots only, both non-empty strings, and user arguments
// would start at index 2
const argv = process.argv;
console.log(argv.length);
console.log(typeof argv[0], argv[0].length > 0);
console.log(typeof argv[1], argv[1].length > 0);
console.log(argv.slice(2).length);
