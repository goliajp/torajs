// An empty array literal written as an element of an array literal is
// allocated in the element layout, with every binding at the top level.
type Q = { id: number };

const rows1: number[][] = [[]];
rows1[0].push(1);
console.log(rows1);

const rows2: number[][] = [[], [1]];
rows2[0].push(2);
console.log(rows2);

const cube: number[][][] = [[[]]];
cube[0][0].push(1);
console.log(cube);

const more: number[][] = [[5]];
const rows3: number[][] = [...more, []];
rows3[1].push(6);
console.log(rows3);

const rows4 = [[], [1, "a"]];
const r4 = rows4[0];
r4.push("x");
r4.push(2);
console.log(rows4);

const rows5: any[][] = [[], [1]];
const r5 = rows5[0];
r5.push("x");
r5.push(2);
console.log(rows5);

const rows6: string[][] = [[]];
rows6[0].push("s");
console.log(rows6);

const rows7: Q[][] = [[]];
rows7[0].push({ id: 1 });
console.log(rows7);
