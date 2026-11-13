// a real pure-ESM npm package (devalue 6.0.3, "type": "module", no
// dependencies) resolved from node_modules through its package.json
// "exports" map's "import" condition
import { stringify, parse, uneval } from "devalue";

const obj: any = {
  n: 1,
  s: "two",
  neg0: -0,
  nan: NaN,
  inf: -Infinity,
  u: undefined,
  big: 12345678901234567890n,
  d: new Date(Date.UTC(2026, 10, 13, 1, 2, 3)),
  re: /a+b/gi,
  m: new Map<any, any>([["k", 1], [2, "v"]]),
  set: new Set([1, "x"]),
  arr: [1, , 3],
};
obj.self = obj;

const text = stringify(obj);
console.log(text);
const back: any = parse(text);
console.log(back.self === back, back.n, back.s, Object.is(back.neg0, -0), Number.isNaN(back.nan));
console.log(back.inf, back.u, typeof back.big, back.big.toString());
console.log(back.d.toISOString(), back.re.source, back.re.flags);
console.log(back.m.get("k"), back.m.get(2), back.set.has("x"), back.arr.length, 1 in back.arr);
console.log(uneval({ a: [1, 2], b: "q\"uote</script>", c: new Set([3]) }));
