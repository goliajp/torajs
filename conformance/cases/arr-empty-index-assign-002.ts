// An empty array literal stored by index into an array of arrays is
// allocated in the container's element layout, with every binding at
// the top level.
type Q = { id: number };

const rows1: number[][] = [[1]];
rows1[0] = [];
rows1[0].push(1);
console.log(rows1);

const rows2: number[][] = [[1]];
rows2[1] = [];
rows2[1].push(2);
console.log(rows2);

const o: { rows: number[][] } = { rows: [[1]] };
o.rows[0] = [];
o.rows[0].push(3);
console.log(o);

const rows3: string[][] = [["a"]];
rows3[0] = [];
rows3[0].push("b");
console.log(rows3);

const rows4: Q[][] = [[{ id: 1 }]];
rows4[0] = [];
rows4[0].push({ id: 2 });
console.log(rows4);
