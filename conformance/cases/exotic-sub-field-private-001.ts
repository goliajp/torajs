// Private fields of an exotic subclass instance: added in declaration
// order after super() returns, invisible to keys and JSON.
class M extends Map<string, number> {
  #q = 4;
  #r: number;
  a = #b in this;
  #b = 1;
  c = #b in this;
  #d: number;
  e = #d in this;
  bump() {
    this.#q += 1;
    this.#r = this.#q * 2;
    return this.#q + ":" + this.#r;
  }
  static has(o: any) {
    return #q in o;
  }
}
const m = new M([["k", 1]]);
console.log(m.a, m.c, m.e, Object.keys(m).join(","), JSON.stringify(m), m.size);
console.log(m.bump(), m.bump(), M.has(m), M.has({}));

class A extends Array<number> {
  #sum = 0;
  add(x: number) {
    this.push(x);
    this.#sum += x;
    return this.#sum;
  }
}
const a = new A();
a.add(2);
console.log(a.add(5), a.length, Object.keys(a).join(","));

class B extends A {
  #own = "b";
  tag() {
    return this.#own + this.add(1);
  }
}
console.log(new B().tag());
