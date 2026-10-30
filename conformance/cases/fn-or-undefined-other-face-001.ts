// a function arm of another face under an F | undefined slot
type F = (x: number) => number;
function ga(x: any): any { return x + 1; }
const yes = Math.random() < 2;
const h: F | undefined = yes ? ga : undefined;
console.log(h?.(1), h === undefined, typeof h);
function pick(b: boolean): F | undefined { return b ? ga : undefined; }
const p = pick(true);
console.log(p?.(41), pick(false));
const q: F | null = yes ? ga : null;
console.log(q?.(2), q === null);
const r = yes ? ga : undefined;
console.log(r?.(3), typeof r);
