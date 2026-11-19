// Array.prototype with a hole inside its own length: a read of that index
// on an ordinary array continues to Object.prototype, whose accessor sees
// the ordinary array as its receiver.
(Array.prototype as any)[5] = 1;
Object.defineProperty(Object.prototype, "3", {
  get() {
    return this === c2;
  },
  configurable: true,
});
const c2: any[] = [];
c2.length = 4;
console.log(c2[3], 3 in c2);
const c3: any[] = new Array(4);
console.log(c3[3] === false, 3 in c3);
