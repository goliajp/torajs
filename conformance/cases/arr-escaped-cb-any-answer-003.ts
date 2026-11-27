// filter and forEach over an array whose elements an any alias
// replaced: the predicate's answer is tested as the value it is, and
// a discarded answer is released as the value it is
type P = { k: number };
{
  const q: any = [0, 1, "", "a"];
  let m: string[] = [];
  m = q as string[];
  console.log(JSON.stringify(m.filter((v) => v)));
  const p = (v: string) => v;
  console.log(JSON.stringify(m.filter(p)));
  m.forEach((v) => v);
}
{
  const q: any = ["a", "", 0, 2];
  let m: number[] = [];
  m = q as number[];
  console.log(JSON.stringify(m.filter((v) => v)));
}
{
  const q: any = [0, 1, null];
  let m: P[] = [];
  m = q as P[];
  console.log(JSON.stringify(m.filter((v) => v)));
  m.forEach((v) => v);
}
{
  const s: any[] = [0, 1];
  console.log(JSON.stringify(s.filter((v: string) => v)));
}
{
  const q: any = [0, 1];
  let m: (() => string)[] = [];
  m = q as (() => string)[];
  console.log(JSON.stringify(m.filter((f) => f)));
  let n: number[][] = [];
  n = q as number[][];
  console.log(JSON.stringify(n.filter((v) => v)));
}
console.log("done");
