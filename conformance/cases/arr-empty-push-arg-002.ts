// An empty array literal pushed or unshifted into an array of arrays is
// allocated in the container's element layout, with every binding at
// the top level.
type Q = { id: number };

const rows1: number[][] = [[1]];
rows1.push([]);
rows1[1].push(1);
console.log(rows1);

const rows2: number[][] = [[1]];
rows2.unshift([]);
rows2[0].push(2);
console.log(rows2);

const rows3: number[][] = [];
rows3.push([], [3]);
rows3[0].push(4);
console.log(rows3);

const o: { rows: number[][] } = { rows: [[1]] };
o.rows.push([]);
o.rows[1].push(6);
console.log(o);

const rows4: string[][] = [["a"]];
rows4.push([]);
rows4[1].push("b");
console.log(rows4);

const rows5: Q[][] = [[{ id: 1 }]];
rows5.push([]);
rows5[1].push({ id: 2 });
console.log(rows5);
