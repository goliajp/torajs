// A class whose heritage is a typed array.
class Bytes extends Uint8Array {
  sum(): number {
    let s = 0;
    for (let i = 0; i < this.length; i++) s += this[i];
    return s;
  }
}
const b = new Bytes(3);
b[0] = 4;
b[2] = 5;
console.log(b.length, b.sum(), b instanceof Uint8Array);
const a: any = b;
console.log(a[2], a.length);
