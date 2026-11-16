// An empty array literal written as an element of an array literal is
// allocated in the element layout: of the declared array type, or of a
// non-empty sibling that anchors the literal (an any-element sibling
// gives an any-element block). Each case stores into the empty element.
type Q = { id: number };

function declaredNumber(): void {
  const rows: number[][] = [[]];
  rows[0].push(1);
  console.log(rows);
}

function declaredWithSibling(): void {
  const rows: number[][] = [[], [1]];
  rows[0].push(2);
  console.log(rows);
}

function deeper(): void {
  const cube: number[][][] = [[[]]];
  cube[0][0].push(1);
  console.log(cube);
}

function afterSpread(): void {
  const more: number[][] = [[5]];
  const rows: number[][] = [...more, []];
  rows[1].push(6);
  console.log(rows);
}

function mixedSibling(): void {
  const rows = [[], [1, "a"]];
  const r0 = rows[0];
  r0.push("x");
  r0.push(2);
  console.log(rows);
}

function anyRows(): void {
  const rows: any[][] = [[], [1]];
  const r0 = rows[0];
  r0.push("x");
  r0.push(2);
  console.log(rows);
}

function stringRows(): void {
  const rows: string[][] = [[]];
  rows[0].push("s");
  console.log(rows);
}

function objectRows(): void {
  const rows: Q[][] = [[]];
  rows[0].push({ id: 1 });
  console.log(rows);
}

declaredNumber();
declaredWithSibling();
deeper();
afterSpread();
mixedSibling();
anyRows();
stringRows();
objectRows();
