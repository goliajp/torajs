// A var read before its declaration reads undefined (§10.2.11 step 27,
// §14.3.2) in the positions that hand the value on: printed directly,
// compared with Object.is, pushed in a loop, passed to a constructor, used as a computed key, and as the base of a property or
// element read (§13.3.2.1: reading a property of undefined throws a
// TypeError). Also a top-level var written before its declaration.
class P { constructor(public t: string) {} }
function report(tag: string, e: any): void {
  console.log(tag, "threw", e instanceof TypeError);
}
function h(): void {
  console.log("direct", n, s);
  console.log("is", Object.is(n, undefined), Object.is(s, undefined));
  const nums: number[] = [];
  const strs: string[] = [];
  let i = 0;
  while (i < 2) { nums.push(n); strs.push(s); i++; }
  console.log("pushed", nums.length, nums[0] === undefined, strs[1] === undefined);
  const p = new P(s);
  console.log("ctor", p.t === undefined);
  const d: { [k: string]: number } = { undefined: 4 };
  console.log("key", d[s]);
  try { console.log(s.length); } catch (e: any) { report("member", e); }
  try { console.log(s[0]); } catch (e: any) { report("index", e); }
  var n: number = 1;
  var s: string = "q";
  console.log("after", n, s, s.length);
}
h();
function showTop(): string { return `${tw === undefined} ${typeof tw} ${tn === undefined}`; }
console.log("top 0", showTop());
tw = "w";
tn = 8;
console.log("top 1", showTop(), tw, tn);
var tw: string = "v";
var tn: number = 9;
console.log("top 2", showTop(), tw, tn);
