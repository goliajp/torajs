// a reducer over an array whose elements an any alias replaced: the
// typed element parameter hands the call to the all-any copy, which
// answers in whatever kind the values give, and the accumulator keeps
// that answer as it is
{
  const q: any = [1, 2];
  let m: string[] = [];
  m = q as string[];
  const r = m.reduce((a: any, b) => a + b, 0);
  console.log(typeof r, JSON.stringify(r));
  const l = m.reduceRight((a: any, b) => a + b, 0);
  console.log(typeof l, JSON.stringify(l));
  const n = m.reduce((a: any, b) => a + b);
  console.log(typeof n, JSON.stringify(n));
  const e = m.reduce((a: any, b: string) => b, 0);
  console.log(typeof e, JSON.stringify(e));
  const er = m.reduceRight((a: any, b: string) => b, 0);
  console.log(typeof er, JSON.stringify(er));
}
{
  const q: any = ["a", "b"];
  let m: number[] = [];
  m = q as number[];
  const r = m.reduce((a: any, b: number): number => b, 0);
  console.log(typeof r, JSON.stringify(r));
}
{
  const q: any = [1, "x"];
  let m: boolean[] = [];
  m = q as boolean[];
  const r = m.reduce((a: any, b: boolean) => b, false);
  console.log(typeof r, JSON.stringify(r));
}
{
  const q: any = [null, { k: 1 }];
  let m: string[] = [];
  m = q as string[];
  const r = m.reduce((a: any, b) => a + b, 0);
  console.log(typeof r, JSON.stringify(r));
}
{
  const q: any = [1, 2];
  let m: string[] = [];
  m = q as string[];
  function add(a: any, b: string) {
    return a + b;
  }
  console.log(JSON.stringify(m.reduce(add, 0)));
  const f = (a: any, b: string) => a + b;
  console.log(JSON.stringify(m.reduce(f, 0)));
  function cat(x: string[]): any {
    return x.reduce((a: any, b) => a + b, 0);
  }
  console.log(JSON.stringify(cat(m)));
}
{
  const m: any[] = [1, 2];
  const r = m.reduce((a: any, b: string) => a + b, 0);
  console.log(typeof r, JSON.stringify(r));
}
