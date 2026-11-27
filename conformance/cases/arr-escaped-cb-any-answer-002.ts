// a reducer whose element parameter is an object, an array or a
// function type answers the element as it is when an any alias left
// plain numbers in the array
type P = { k: number };
{
  const q: any = [1, 2];
  let m: P[] = [];
  m = q as P[];
  const r = m.reduce((a: any, b: P) => b, 0);
  console.log(typeof r, JSON.stringify(r));
}
{
  const q: any = [1, 2];
  let m: number[][] = [];
  m = q as number[][];
  const r = m.reduce((a: any, b: number[]) => b, 0);
  console.log(typeof r, JSON.stringify(r));
}
{
  const q: any = [1, 2];
  let m: (() => string)[] = [];
  m = q as (() => string)[];
  const r = m.reduce((a: any, f: () => string) => f, 0);
  console.log(typeof r, JSON.stringify(r));
}
