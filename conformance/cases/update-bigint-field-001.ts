// `++` / `--` on a bigint property step it as a BigInt (§13.4.2.1 -
// §13.4.5.1:
// ToNumeric hands the BigInt back, then BigInt::add(x, 1n)), on an
// object literal, a class field, `this`, a call's answer, and a frozen
// object, whose store throws after the step.
const o = { n: 5n, tag: "o" };
console.log(o.n++, o.n);
console.log(++o.n, o.n);
console.log(o.n--, o.n);
console.log(--o.n, o.n);

class Counter {
  hits: bigint = 0n;
  big: bigint = 2n ** 70n;
  bump(): bigint {
    this.hits++;
    ++this.hits;
    return this.hits;
  }
}
const c = new Counter();
console.log(c.bump(), c.bump(), c.hits);
c.big--;
console.log(c.big, typeof c.big);

function make(): { n: bigint } {
  return { n: 41n };
}
console.log(make().n++, ++make().n);

let total = { sum: 0n };
for (let i = 0; i < 1000; i++) {
  total.sum++;
}
console.log(total.sum);

const frozen = Object.freeze({ n: 1n });
try {
  frozen.n++;
  console.log("NO THROW");
} catch (e: any) {
  console.log(e instanceof TypeError, frozen.n);
}

const held: { n: bigint } = { n: 9n };
const seen = held.n;
held.n++;
console.log(seen, held.n);
