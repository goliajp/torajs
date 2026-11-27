// flatMap, findLast / findLastIndex, reduceRight and an annotated
// forEach callback over arrays whose elements an any alias replaced
type P = { k: number };
{
  const q: any = [1, 2];
  let m: number[][] = [];
  m = q as number[][];
  console.log(JSON.stringify(m.flatMap((v) => v)));
  console.log(m.reduceRight((a: any, b) => a + JSON.stringify(b), ""));
  let f: (() => number)[] = [];
  f = q as (() => number)[];
  console.log(JSON.stringify(f.flatMap((g) => [typeof g])));
}
{
  const q: any = [1, 2, 0];
  let m: P[] = [];
  m = q as P[];
  console.log(m.findLastIndex((v) => v));
  let f: (() => number)[] = [];
  f = q as (() => number)[];
  console.log(JSON.stringify(f.findLast((v) => v)), f.findLastIndex((v) => v));
}
{
  const q: any = [1, 2];
  let m: P[] = [];
  m = q as P[];
  const out: any[] = [];
  m.forEach((v): P => {
    out.push(v);
    return v;
  });
  console.log(JSON.stringify(out));
}
