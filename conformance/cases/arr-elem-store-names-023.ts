// an any value stored by splice() into an inferred object array an array literal spreads
const xs = [{ a: 1 }, { a: 2 }];
const ys = [...xs];
const v: any = 5;
xs.splice(1, 0, v);
console.log(xs.length, typeof xs[1], JSON.stringify(xs), ys.length);
