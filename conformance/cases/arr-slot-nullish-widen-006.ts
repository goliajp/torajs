// an array binding later handed a non-array value keeps the any widening
var src = [1, 2, 3], copy = Array.from(src);
console.log(copy === src, copy.join(","));
src = [[0], [1]];
copy = Array.from(src);
console.log(copy[0] === src[0], copy.length);
src = { 0: "zero", 1: "one", length: 2 };
copy = Array.from(src);
console.log(Array.isArray(copy), copy.join(","));
var ys = [1, 2];
ys = [null, 2];
console.log(ys.join("|"), ys.length);
