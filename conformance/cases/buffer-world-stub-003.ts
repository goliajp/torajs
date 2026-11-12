// A buffer constructor taken as a value and constructed through it.
const C: any = Uint8Array;
const v: any = new C(2);
v[1] = 300;
console.log(v.length, v[0], v[1], v);
const B: any = ArrayBuffer;
const D: any = DataView;
const dv: any = new D(new B(4));
dv.setUint16(0, 513);
console.log(dv.getUint8(0), dv.getUint8(1), dv.byteLength);
