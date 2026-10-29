// A store loop into an array the function owns keeps the array's flag
// bits in a register and tests them on every store. The loop is copied
// for a run that enters with the bits clear, the test and its cold arm
// gone from the copy; the loop as it was stays for a run that enters
// with them set. `ring` takes the copy on both string widths (its
// array read back by index: a call handed the array would keep the
// header reads in memory); `nums` is the same store on numbers, and
// `marked` deletes or freezes its array first, which hands the array
// out and keeps every store's test in place.
function ring(prefix: string, tail: string, n: number): string {
  const r: string[] = ['a', 'b', 'c', 'd'];
  let total = 0;
  for (let i = 0; i < n; i = i + 1) {
    const s = prefix + tail;
    r[i & 3] = s;
    total = total + s.charCodeAt(i & 7);
  }
  return `${total} ${r[0]}|${r[1]}|${r[2]}|${r[3]}`;
}
console.log(ring('abcdefgh', 'ij', 37));
console.log(ring('αβγδεζηθ', 'ικ', 5));
console.log(ring('', 'xyzxyzxy', 0));
console.log(ring('klmnopqr', 'st', 2));

function nums(n: number): string {
  const r: number[] = [0, 0, 0, 0, 0];
  let acc = 0;
  for (let i = 0; i < n; i++) {
    r[i % 5] = i * 3;
    acc = acc + r[(i + 1) % 5];
  }
  return `${acc} ${r[0]},${r[1]},${r[2]},${r[3]},${r[4]}`;
}
console.log(nums(23));
console.log(nums(1));

function marked(prefix: string, n: number, how: number): string {
  const r: string[] = ['a', 'b', 'c', 'd'];
  if (how === 1) delete r[2];
  if (how === 2) Object.freeze(r);
  const before = 2 in r;
  let total = 0;
  try {
    for (let i = 0; i < n; i = i + 1) {
      const s = prefix + 'ij';
      r[i & 3] = s;
      total = total + s.charCodeAt(i & 7);
    }
  } catch (e) {
    return `${e instanceof TypeError} ${r.join('|')}`;
  }
  return `${before} ${total} ${r.join('|')} ${2 in r}`;
}
for (const how of [0, 1, 2]) {
  console.log(marked('abcdefgh', 37, how));
  console.log(marked('klmnopqr', 2, how));
}
