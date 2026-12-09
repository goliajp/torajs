// null stored by splice() into an unannotated number array
const xs = [1, 2];
xs.splice(1, 0, null);
console.log(xs.length, JSON.stringify(xs));
