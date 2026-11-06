// A method of an Array subclass, read off an any value and re-bound
// with call and apply. No instance of a plain class escapes.
class P {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
  twice(): number {
    return this.x * 2;
  }
}
class A extends Array<number> {
  total(): number {
    let s = 0;
    for (let i = 0; i < this.length; i++) s += this[i];
    return s;
  }
}
console.log(new P(3).twice());
const arr: any = new A();
arr.push(1, 2, 3);
const total = arr.total;
console.log(total.call([10, 20]));
console.log(total.apply([4, 5, 6], []));
console.log(arr.total());
