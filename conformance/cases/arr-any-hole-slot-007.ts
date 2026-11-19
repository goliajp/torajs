// A hole of an `any[]` reads through the prototype chain's digit keys,
// with the original array as the accessor's receiver.
const c: any[] = [];
c.length = 4;
(Array.prototype as any)[1] = "p";
(Object.prototype as any)[2] = "o";
for (let i = 0; i < 4; i++) console.log(i, c[i], i in c, c.hasOwnProperty(i));
Object.defineProperty(Array.prototype, "3", {
  get() {
    return this.length;
  },
  configurable: true,
});
console.log(c[3]);
console.log(Object.getOwnPropertyDescriptor(c, 1), c[1]);
delete (Array.prototype as any)[1];
delete (Object.prototype as any)[2];
delete (Array.prototype as any)[3];
console.log(c[1], c[2], c[3], 1 in c);
