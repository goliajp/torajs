// A top-level destructuring, or a declaration of several names, binds a
// name of the Error hierarchy as surely as a single declaration does:
// the program's own binding is what its references read.
const lib: any = { TypeError: "mine" };
const { TypeError } = lib;
let a = 1,
  RangeError = 41;
console.log(TypeError, a + RangeError);
