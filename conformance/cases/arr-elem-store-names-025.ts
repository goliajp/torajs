// null stored by splice() into an annotated (number | null)[]
const xs: (number | null)[] = [1, 2];
xs.splice(1, 0, null);
console.log(xs.length, JSON.stringify(xs));
