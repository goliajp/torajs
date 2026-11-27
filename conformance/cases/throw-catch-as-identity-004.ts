// An array an async function throws, or a promise rejects with, is the
// same array where an `await` inside a try hands it to the catch.
const xs = [10, 20, 30];
async function boom(): Promise<void> { throw xs; }
async function viaThrow(): Promise<void> {
  let keep: number[] = [];
  try { await boom(); } catch (e) { keep = e as number[]; }
  keep.push(40);
  console.log(xs.length, keep.length, keep === xs);
}
const ys = [1, 2];
async function viaReject(): Promise<void> {
  let keep: number[] = [];
  try { await new Promise<void>((_, reject) => reject(ys)); } catch (e) { keep = e as number[]; }
  keep.push(3);
  console.log(ys.length, keep.length, keep === ys);
}
async function main(): Promise<void> {
  await viaThrow();
  await viaReject();
}
main();
