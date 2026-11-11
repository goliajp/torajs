// a split part (and a built string) as the key of an update, of a read-then-store, of a
// typed array's keyed read, and as an operand of Object.is next to an
// any value
function bump(s: string): any {
  const o: any = {};
  for (const p of s.split(" ")) o[p] = 0;
  for (const p of s.split(" ")) o[p]++;
  for (const p of s.split(" ")) ++o[p];
  return o;
}
function tally(s: string): any {
  const o: any = {};
  for (const p of s.split(" ")) o[p] = (o[p] || 0) + 1;
  return o;
}
function arrKeys(s: string): any[] {
  const xs: number[] = [10, 20, 30];
  const out: any[] = [];
  for (const p of s.split(",")) out.push(xs[p]);
  return out;
}
function same(s: string, probe: any): number {
  let n = 0;
  for (const p of s.split(",")) {
    if (Object.is(probe, p)) n++;
    if (Object.is(p, probe)) n++;
  }
  return n;
}
console.log(JSON.stringify(bump("a b a c a b")));
console.log(JSON.stringify(tally("x y x z x")));
console.log(JSON.stringify(arrKeys("0,2,length,3,1")));
console.log(same("ab,cd,ab,ef", "ab"), same("ab,cd", 1));
function builtKey(n: number): string {
  const o: any = {};
  const s = "k" + String(n);
  o[s] = 0;
  for (let i = 0; i < 3; i++) o[s]++;
  o[s] += 10;
  return s + "=" + String(o[s]);
}
console.log(builtKey(7), builtKey(8));
