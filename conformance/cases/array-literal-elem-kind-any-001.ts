// A typed block stored as an element of an array literal whose
// elements are `any[]` keeps its raw slots, so it carries its element
// kind like every other place a typed block meets an `any` slot, and
// the readers of the element see the values it holds.
function keep(x: number[], s: string[]) {
  const rows: any[][] = [x, s];
  console.log(JSON.stringify(rows), rows[0][1], rows[1][0], typeof rows[0][0]);
  rows[1].push({ k: 1 });
  console.log(JSON.stringify(rows[1]), rows[1].length);
}
keep([1, 2.5], ["a", "b"]);
