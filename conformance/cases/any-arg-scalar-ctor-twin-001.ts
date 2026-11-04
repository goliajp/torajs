// A class whose static method, an arrow inside a method and an async
// method build instances of it with numbers.

class V {
  x: number
  static n = 0
  constructor(x: number) {
    this.x = x
  }
  static mk(k: number): V {
    this.n++
    return new V(k)
  }
  sc(k: number): V[] {
    return [this.x, this.x + 1].map((v) => new V(v * k))
  }
  async am(k: number): Promise<V> {
    await 0
    return new V(this.x * k)
  }
}
console.log(V.mk(2).x, V.n, new V(1).sc(3).map((v) => v.x).join(","))
new V(2).am(3).then((v) => console.log(v.x, typeof v.x))
