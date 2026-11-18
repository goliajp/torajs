// many Map walks whose callback returns a heap value and then throws:
// each round's caught error and the fresh objects after it read back intact
class P {
  a: number;
  b: string;
  constructor(a: number, b: string) {
    this.a = a;
    this.b = b;
  }
}

const m = new Map<number, string>([[1, "a"], [2, "b"], [3, "c"]]);
let acc = 0;
let caught = 0;
for (let i = 0; i < 3000; i++) {
  try {
    m.forEach((v, k) => {
      if (k == 3) throw new Error(v + i);
      return new P(k + i, v);
    });
  } catch (e) {
    const p = new P(i, "p");
    const q = new P(1, "q");
    acc += p.a + q.a + (e as Error).message.length;
    caught++;
  }
}
console.log(acc, caught);
