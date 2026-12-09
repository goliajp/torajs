// A method replaced at run time returns `null` or `undefined` where its
// declaration says `string`; the `&&` that joins it with a string holds
// that value, and every read of the result sees `null` or `undefined`.
class Named { name(): string { return "q"; } }
const named = new Named();
let back: any = null;
Named.prototype.name = function () { return back; };
const pick = named.name;
const lead: string = "a";

function show(t: string): string {
  return typeof t + ":" + t + ":" + (t === null) + ":" + (t === undefined);
}
function len(t: string): number { return t.length; }

function report(label: string, x: string): void {
  console.log(label, x, typeof x, x === null, x === undefined, x == null);
  try {
    console.log(x.length);
  } catch (e) {
    console.log("length", e instanceof TypeError);
  }
  console.log(`<${x}>`, x + "!");
  const m = new Map<string, number>();
  m.set(x, 1);
  console.log(m.size, m.get(x), m.has(x));
  console.log(JSON.stringify(x), JSON.stringify({ k: x }), JSON.stringify([x]));
  console.log(show(x));
  try {
    console.log(len(x));
  } catch (e) {
    console.log("passed length", e instanceof TypeError);
  }
}
back = JSON.parse("null");
const xn = lead && pick.call(named);
report("null", xn);
back = JSON.parse("[]")[0];
const xu = lead && pick.call(named);
report("undefined", xu);
back = JSON.parse('"zz"');
const xs = lead && pick.call(named);
report("string", xs);
console.log(xn === null, xu === undefined, xs);
