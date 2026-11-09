// a .cts entry is a CommonJS module: __filename and __dirname are its
// wrapper's parameters, which it may assign
const first = __filename.slice(__filename.lastIndexOf("/") + 1);
console.log(first, __dirname.length > 0);
__filename = "assigned";
__dirname = 7 as any;
console.log(__filename, __dirname, typeof __dirname);
