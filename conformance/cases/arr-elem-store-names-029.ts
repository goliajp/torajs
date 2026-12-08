// null stored by toSpliced into the product of an annotated (number | null)[]
const xs: (number | null)[] = [1, 2];
const ys = xs.toSpliced(1, 0, null);
console.log(xs.length, ys.length, JSON.stringify(ys));
