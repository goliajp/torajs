// an array literal arm of a conditional under a nullable array slot is
// laid out by the declared element type, as it is written directly
const far = process.argv.length > 99;
const near = !far;

const a: (number | string)[] | undefined = far ? undefined : [1, 2];
a!.push("x");
console.log(a![0], a![2], a!.length, typeof a![2]);

const b: any[] | undefined = near ? [1, 2] : undefined;
b!.push("y");
b!.push({ k: 3 });
console.log(b![0], b![2], b![3].k, b!.length);

const c: number[][] | undefined = near ? [[1]] : undefined;
c!.push([2, 3]);
console.log(c![0][0], c![1][1], c!.length);

const d: (number | string)[] | null = near ? [1, 2] : null;
d!.push("z");
console.log(d![0], d![2], d!.join(","));

const e: (number | undefined)[] | undefined = far ? undefined : [1, 2];
e!.push(undefined);
console.log(e![2], e!.length);

const g: (number | string)[] | undefined = far ? [1, 2] : undefined;
console.log(g === undefined, typeof g);

function pick(on: boolean): (number | undefined)[] | null {
  const r: (number | undefined)[] | null = on ? [7] : null;
  return r;
}
const p = pick(near);
p!.push(undefined);
console.log(p!.length, p![0], p![1]);
console.log(pick(far) === null);
