// Methods read and write the fields through `this`.
class Counter extends Map<string, number> {
  hits = 0;
  last = "";
  bump(k: string) {
    this.hits++;
    this.hits += 1;
    this.last = k;
    this.set(k, (this.get(k) ?? 0) + 1);
    return this.hits;
  }
  report() {
    return this.last + ":" + this.hits + ":" + this.size;
  }
}
const c = new Counter();
c.bump("a");
c.bump("b");
console.log(c.bump("a"), c.report(), Object.keys(c).join(","));

class Stack extends Array<number> {
  peak = 0;
  add(x: number) {
    this.push(x);
    if (x > this.peak) this.peak = x;
    return this;
  }
}
const s = new Stack().add(3).add(9).add(4);
console.log(s.length, s.peak, s.join("-"));
