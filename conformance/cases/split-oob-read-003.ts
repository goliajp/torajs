// a split result kept in an annotated binding or an array of arrays
// still answers undefined past its end
const s = "a,b,c";
let last: string[] = [];
for (let i = 0; i < 2; i = i + 1) {
  const parts = s.split(",");
  last = parts;
}
console.log(last[5], last[last.length], last[last.length - 1]);
console.log(last[5] === undefined, typeof last[5], last[5] ?? "d");
try { console.log(last[5].length); } catch (e) { console.log((e as Error).name); }
const lines: string[] = ["a,b,c", "d,e"];
const rows: string[][] = [];
for (let i = 0; i < 2; i = i + 1) {
  rows.push([]);
}
for (let i = 0; i < 4; i = i + 1) {
  const parts = lines[i & 1].split(",");
  rows[i & 1] = parts;
}
for (let j = 0; j < rows.length; j = j + 1) {
  const row = rows[j];
  console.log(row[row.length - 1], row[row.length], row[9] === undefined, typeof row[9], row[9] ?? "d");
  try { console.log(row[9].length); } catch (e) { console.log((e as Error).name); }
}
