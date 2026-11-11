// a patched Promise.prototype.then is the one the adoption job calls
const orig = Promise.prototype.then;
let calls = 0;
const inner = Promise.resolve(2);
Promise.prototype.then = function (this: any, a: any, b: any) {
  if (this === inner) calls++;
  return orig.call(this, a, b);
};
Promise.resolve(1)
  .then(() => inner)
  .then((v: any) => console.log("patched then", v, calls));
