// An empty array literal returned from a function of a declared array
// return type is allocated in that type's layout, with the results
// bound at the top level.
function mk(): number[] {
  return [];
}

function mkRows(): number[][] {
  return [[]];
}

const a = mk();
a.push(1);
console.log({ v: a });
const arrow = (): number[] => [];
const b = arrow();
b.push(2);
console.log({ v: b });
const rows = mkRows();
rows[0].push(3);
console.log({ v: rows });
