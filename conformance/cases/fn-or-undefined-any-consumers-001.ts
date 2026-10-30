// a function-or-undefined choice handed to every kind of consumer
type F = (x: number) => number;
function a1(x: number): number { return x + 10; }
const yes = Math.random() < 2;
const no = !yes;
const xs: any[] = [];
xs.push(yes ? a1 : undefined, no ? a1 : undefined);
console.log(xs.length, typeof xs[0], xs[1]);
const ys: (F | undefined)[] = [];
ys.push(yes ? a1 : undefined);
ys[1] = no ? a1 : undefined;
console.log(ys.length, ys[0]?.(1), ys[1]);
const zs: any[] = [0, 0];
zs[0] = yes ? a1 : undefined;
zs[1] = no ? a1 : undefined;
console.log(typeof zs[0], zs[1]);
const fl: any[] = new Array(2);
fl.fill(no ? a1 : undefined);
console.log(fl[0], fl.length);
const o: any = {};
o.k = yes ? a1 : undefined;
o.u = no ? a1 : undefined;
console.log(typeof o.k, o.u, "u" in o);
const m = new Map<string, F | undefined>();
m.set("a", yes ? a1 : undefined);
m.set("b", no ? a1 : undefined);
console.log(m.get("a")?.(2), m.get("b"), m.size);
console.log(`${no ? a1 : undefined}`, String(no ? a1 : undefined));
console.log(JSON.stringify({ f: yes ? a1 : undefined, n: 1 }));
console.log([...[yes ? a1 : undefined]].length);
function retAny(b: boolean): any { return b ? a1 : undefined; }
console.log(typeof retAny(true), retAny(false));
console.log((yes ? a1 : undefined) == null, (no ? a1 : undefined) == null);
console.log(!!(yes ? a1 : undefined), !(no ? a1 : undefined));
const t = [yes ? a1 : undefined] as const;
console.log(t.length);
const obj = { g: no ? a1 : undefined, h: yes ? a1 : undefined };
console.log(obj.g, obj.h?.(5), Object.keys(obj).length);
