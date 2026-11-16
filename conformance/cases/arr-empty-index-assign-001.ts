// An empty array literal stored by index into an array of arrays is
// allocated in the container's element layout, replacing an element or
// appending one; each case stores into it after.
type Q = { id: number };

function replace(): void {
  const rows: number[][] = [[1]];
  rows[0] = [];
  rows[0].push(1);
  console.log(rows);
}

function append(): void {
  const rows: number[][] = [[1]];
  rows[1] = [];
  rows[1].push(2);
  console.log(rows);
}

function fieldReceiver(): void {
  const o: { rows: number[][] } = { rows: [[1]] };
  o.rows[0] = [];
  o.rows[0].push(3);
  console.log(o);
}

function stringRows(): void {
  const rows: string[][] = [["a"]];
  rows[0] = [];
  rows[0].push("b");
  console.log(rows);
}

function objectRows(): void {
  const rows: Q[][] = [[{ id: 1 }]];
  rows[0] = [];
  rows[0].push({ id: 2 });
  console.log(rows);
}

function anyRows(): void {
  const rows: any[][] = [[1]];
  rows[0] = [];
  rows[0].push("x");
  console.log(rows);
}

replace();
append();
fieldReceiver();
stringRows();
objectRows();
anyRows();
