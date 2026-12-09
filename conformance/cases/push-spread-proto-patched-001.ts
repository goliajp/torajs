// Array.prototype.push replaced: a push spread on an array calls the
// replacement once, with every element
const orig = Array.prototype.push;
let seen = 0;
Array.prototype.push = function (...a: any[]) {
  seen = seen + 1;
  console.log("patched push", a.length);
  return orig.apply(this, a);
};
const xs: number[] = [9];
const ys: number[] = [1, 2, 3];
xs.push(...ys);
xs.push(0, ...ys);
Array.prototype.push = orig;
console.log("seen", seen, "len", xs.length, xs.join(","));
