// A buffer reached only through constructor and prototype cells taken
// as values: Reflect.construct over the constructor, a prototype
// method called with a typed `this`, the abstract parent's accessor.
const v: any = Reflect.construct(Float64Array, [2]);
v[0] = 1.5;
console.log(v[0], v.length, v.BYTES_PER_ELEMENT);
const fill: any = Uint8Array.prototype.fill;
const u: any = Reflect.construct(Uint8Array, [3]);
fill.call(u, 7);
console.log(u[0], u[2]);
const proto: any = Object.getPrototypeOf(Int16Array.prototype);
const len: any = Object.getOwnPropertyDescriptor(proto, "length");
console.log(len.get.call(Reflect.construct(Int16Array, [4])));
