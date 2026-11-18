// a `number[]` kept reachable through an `any` and handed a string:
// the element keeps the string, `join` spells it as given
const xs: number[] = [];
(globalThis as any).keep = xs;
const v: any = JSON.parse('"a"');
xs.push(v);
xs.push(2);
console.log(xs.join(","), typeof xs[0]);
