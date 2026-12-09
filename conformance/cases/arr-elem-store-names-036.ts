// undefined stored into an unannotated number array
const xs = [1, 2];
xs.fill(undefined, 1);
console.log(xs.length, JSON.stringify(xs), String(xs[1]));
