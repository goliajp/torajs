// a static method with a typed parameter calls a method on a local
// instance, directly and as a method value on another receiver
class P {
  get(): number {
    return 1;
  }
}
class Q {
  static mk(n: number): number {
    const p = new P();
    return p.get() + n;
  }
}
console.log(Q.mk(1));
const mk: any = Q.mk;
console.log(mk.call({}, 1));
