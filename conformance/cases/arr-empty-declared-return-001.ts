// An empty array literal returned from a function of a declared array
// return type is allocated in that type's layout, bare or nested.
type Q = { id: number };

function mk(): number[] {
  return [];
}

function mkRows(): number[][] {
  return [[]];
}

function mkS(): string[] {
  return [];
}

function mkQ(): Q[] {
  return [];
}

function show(): void {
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
  const s = mkS();
  s.push("s");
  console.log(s);
  const q = mkQ();
  q.push({ id: 4 });
  console.log(q);
}

show();
