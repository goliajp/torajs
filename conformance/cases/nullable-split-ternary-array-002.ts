// a nested conditional of array literals under a declared nullable
// array slot lays each literal out by the declared element type
const far = process.argv.length > 99;
const near = !far;

const e: (number | undefined)[] | undefined = far ? undefined : near ? [1, 2] : [3];
e!.push(undefined);
console.log(e![2], e!.length);

const f: (number | undefined)[] | undefined = far ? undefined : far ? [1, 2] : [3];
f!.push(undefined);
console.log(f![0], f![1], f!.length);

const g: (number | string)[] | null = near ? (far ? [1] : [2, 3]) : null;
g!.push("x");
console.log(g!.join(","));

const xs: number[] = [4];
const k: number[] | undefined = far ? undefined : near ? xs : [5];
console.log(k![0], k!.length);
