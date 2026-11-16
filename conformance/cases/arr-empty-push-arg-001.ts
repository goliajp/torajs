// An empty array literal pushed or unshifted into an array of arrays is
// allocated in the container's element layout, one argument or several,
// through a name or a field receiver; each case stores into it after.
type Q = { id: number };

function pushOne(): void {
  const rows: number[][] = [[1]];
  rows.push([]);
  rows[1].push(1);
  console.log(rows);
}

function unshiftOne(): void {
  const rows: number[][] = [[1]];
  rows.unshift([]);
  rows[0].push(2);
  console.log(rows);
}

function pushMany(): void {
  const rows: number[][] = [];
  rows.push([], [3]);
  rows[0].push(4);
  console.log(rows);
}

function unshiftMany(): void {
  const rows: number[][] = [[9]];
  rows.unshift([], []);
  rows[1].push(5);
  console.log(rows);
}

function fieldReceiver(): void {
  const o: { rows: number[][] } = { rows: [[1]] };
  o.rows.push([]);
  o.rows[1].push(6);
  console.log(o);
}

function stringRows(): void {
  const rows: string[][] = [["a"]];
  rows.push([]);
  rows[1].push("b");
  console.log(rows);
}

function objectRows(): void {
  const rows: Q[][] = [[{ id: 1 }]];
  rows.push([]);
  rows[1].push({ id: 2 });
  console.log(rows);
}

function anyRows(): void {
  const rows: any[][] = [[1]];
  rows.push([]);
  rows[1].push("x");
  console.log(rows);
}

pushOne();
unshiftOne();
pushMany();
unshiftMany();
fieldReceiver();
stringRows();
objectRows();
anyRows();
