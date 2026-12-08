// null stored by fill() into an unannotated number array
const xs = [1, 2];
xs.fill(null, 1);
console.log(xs.length, JSON.stringify(xs));
