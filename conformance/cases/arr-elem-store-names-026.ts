// null stored by fill() into an annotated (number | null)[]
const xs: (number | null)[] = [1, 2];
xs.fill(null, 1);
console.log(xs.length, JSON.stringify(xs));
