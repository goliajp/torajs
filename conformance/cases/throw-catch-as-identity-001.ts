// A thrown array caught and stored through an `as` assertion is the
// same array: the assertion converts nothing, so a write through the
// binding shows through the thrown one.
const xs = [10, 20, 30, 40, 50];
let keep: number[] = [];
try { throw xs; } catch (e) { keep = e as number[]; }
keep.push(60);
console.log(xs.length, keep.length, keep === xs);

function local(): void {
  const ys = [1.5, 2.5];
  let k: number[] = [];
  try { throw ys; } catch (e) { k = e as number[]; }
  k[0] = 9.5;
  console.log(ys[0], k[0], k === ys);
}
local();

let g: string[] = [];
function intoGlobal(): void {
  const ss = ["a", "b"];
  try { throw ss; } catch (e) { g = e as string[]; }
  g.push("c");
  console.log(ss.length, g.length, g === ss);
}
intoGlobal();

const bs = [true, false];
let kb: boolean[] = [];
try { throw bs; } catch (e: unknown) { kb = e as boolean[]; }
kb[0] = false;
console.log(bs[0], kb === bs);

const os = [{ v: 1 }, { v: 2 }];
let ko: { v: number }[] = [];
try { throw os; } catch (e) { ko = e as unknown as { v: number }[]; }
ko.push({ v: 3 });
console.log(os.length, ko === os);

const ns = [7, 8];
let unann = [0];
try { throw ns; } catch (e) { unann = e as number[]; }
unann.push(9);
console.log(ns.length, unann === ns);
