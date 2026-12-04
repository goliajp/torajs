// match / matchAll / search over an undefined pattern reach RegExpCreate,
// whose RegExpInitialize reads undefined as the empty pattern, not as the
// string "undefined". The computed-key object literal makes the program
// send its any patterns through the symbol lane, typed receivers included;
// an any receiver coerces its pattern in the runtime method switch.
const k = "kk" + String(process.argv.length);
const o: any = { [k]: 1 };
const u: any = o.nope;
console.log(JSON.stringify("abc".match(u)), "abc".search(u), [..."abc".matchAll(u)].length);
console.log("xundefined".search(u), JSON.stringify("xundefined".match(u)));
function f(p: any): string {
  return JSON.stringify("abc".match(p)) + " " + "abc".search(p) + " " + [..."abc".matchAll(p)].length;
}
console.log(f(o.nope));
console.log(f(undefined));
const s: any = "xundefined";
console.log(JSON.stringify(s.match(u)), s.search(u), [...s.matchAll(u)].length);
console.log(JSON.stringify(s.match(undefined)), s.search(undefined), [...s.matchAll(undefined)].length);
// a string "undefined" is still a literal pattern
const w: any = "undefined";
console.log(JSON.stringify("xundefined".match(w)), "xundefined".search(w), f(w));
console.log(o[k]);
