// a `boolean[]` kept reachable through an `any` and handed a string
const xs: boolean[] = [];
(globalThis as any).keep = xs;
const v: any = JSON.parse('"a"');
xs.push(v);
xs.push(false);
console.log(xs.join(","), typeof xs[0]);
