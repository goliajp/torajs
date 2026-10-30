// An object literal that stays in its function stores a value its
// optional number member's slot cannot spell (null, a string, an
// object) through the any lane; the value must survive the literal
// living in the frame.
interface Q {
  n?: number;
}

function viaIn(a: any): string {
  const o: Q = { n: a };
  const has = "n" in o;
  return String(has) + "|" + String(o.n) + "|" + typeof o.n;
}

console.log(viaIn(null));
console.log(viaIn("q"));
console.log(viaIn(2));
console.log(viaIn(undefined));
console.log(viaIn({ k: 1 }) === "true|[object Object]|object");

function nullish(a: any): number {
  const o: { n?: number; m: number } = { n: a, m: 3 };
  const has = "m" in o;
  return has ? (o.n ?? -1) : 0;
}

console.log(nullish(null), nullish(5), nullish(undefined));

let acc = "";
for (let i = 0; i < 4; i++) {
  const v: any = i % 2 === 0 ? "s" + i : i;
  const o: Q = { n: v };
  acc += ("n" in o) + ":" + o.n + ",";
}
console.log(acc);
