// many Set walks whose callback returns a heap value and then throws:
// each round's caught error and the fresh objects after it read back intact
class P {
  a: number;
  b: string;
  constructor(a: number, b: string) {
    this.a = a;
    this.b = b;
  }
}

const s = new Set<number>([1, 2, 3]);
let acc = 0;
let caught = 0;
for (let i = 0; i < 3000; i++) {
  try {
    s.forEach((v) => {
      if (v == 2) throw new P(v, "thrown");
      return [v, i];
    });
  } catch (e) {
    const p = new P(2, "r");
    const q = new P(3, "s");
    acc += p.a * q.a + (e as P).a;
    caught++;
  }
}
console.log(acc, caught);
