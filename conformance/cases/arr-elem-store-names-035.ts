// undefined stored into an unannotated number array
const xs = [1, 2];
xs.splice(1, 0, undefined);
console.log(xs.length, JSON.stringify(xs), String(xs[1]));
