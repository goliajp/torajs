// An async function awaits a typed promise (number, boolean, string)
// that is still pending when the await runs; a queued job settles it
// later. The function suspends at the await and goes on with the
// settled value only after that job, so the synchronous code after
// each call runs first.
let resNum: (v: number) => void = () => {};
const pNum: Promise<number> = new Promise<number>((r) => {
  resNum = r;
});
async function fNum(): Promise<void> {
  const n: number = await pNum;
  console.log("n", n + 1);
}

let resBool: (v: boolean) => void = () => {};
const pBool: Promise<boolean> = new Promise<boolean>((r) => {
  resBool = r;
});
async function fBool(): Promise<void> {
  const b: boolean = await pBool;
  console.log("b", !b);
}

let resStr: (v: string) => void = () => {};
const pStr: Promise<string> = new Promise<string>((r) => {
  resStr = r;
});
async function fStr(): Promise<void> {
  const s: string = await pStr;
  console.log("s", s + "!", s.length);
}

fNum();
fBool();
fStr().then(() => console.log("fStr settled"));
queueMicrotask(() => resStr("later"));
queueMicrotask(() => resBool(true));
queueMicrotask(() => resNum(41));
console.log("sync");
