// the find family, some and every over an array whose elements an any
// alias replaced test the predicate's answer as the value it is
type P = { k: number };
{
  const q: any = [0, 1, 0];
  let m: string[] = [];
  m = q as string[];
  console.log(JSON.stringify(m.find((v) => v)));
  console.log(m.findIndex((v) => v));
  console.log(JSON.stringify(m.findLast((v) => v)));
  console.log(m.findLastIndex((v) => v));
  console.log(m.some((v) => v), m.every((v) => v));
}
{
  const q: any = ["", "a", ""];
  let m: number[] = [];
  m = q as number[];
  console.log(JSON.stringify(m.find((v) => v)));
  console.log(m.findIndex((v) => v));
  console.log(JSON.stringify(m.findLast((v) => v)));
  console.log(m.findLastIndex((v) => v));
  console.log(m.some((v) => v), m.every((v) => v));
}
{
  const q: any = [0, 1, 0];
  let m: P[] = [];
  m = q as P[];
  console.log(JSON.stringify(m.findLast((v) => v)), m.every((v) => v));
}
{
  const s: any[] = [0, 1];
  console.log(JSON.stringify(s.find((v: string) => v)));
  const q: any = [0, 1];
  let n: number[][] = [];
  n = q as number[][];
  console.log(JSON.stringify(n.find((v) => v)));
}
