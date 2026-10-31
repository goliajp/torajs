// The rest-parameter spelling of the same shapes: a typed rest parameter
// spread from an any[] of mixed elements reaches the callbacks element by
// element, so each result is the one the additions produce at run time.
function sum(...xs: number[]) { return xs.reduce((s, x) => s + x, 0); }
function first(...xs: number[]) { const g = () => xs[0]; return g(); }
function firstPlusLen(...xs: number[]) { const g = () => xs[0] + xs.length; return g(); }
function total(...xs: number[]) { let t = 0; xs.forEach((x) => { t += x; }); return t; }
function sorted(...xs: number[]) { return xs.slice().sort((a, b) => a - b).join(","); }
const nums: any[] = [3, 1, 2];
const mixed: any[] = ["a", 1];
console.log(sum(...nums), sum(...mixed), typeof sum(...mixed));
console.log(first(...nums), first(...mixed), typeof first(...mixed));
console.log(firstPlusLen(...nums), firstPlusLen(...mixed));
console.log(total(...nums), total(...mixed));
console.log(sorted(...nums), sorted(...mixed));
const typed: number[] = [3, 1, 2];
console.log(sum(...typed), first(...typed), firstPlusLen(...typed), total(...typed), sorted(...typed));
