// an any receiver's match / matchAll / search over an undefined pattern:
// RegExpCreate reads undefined as the empty pattern, not the string
// "undefined", so every position matches the empty string.
const d: any = { a: 1 };
const u: any = d.nope;
const s: any = "xundefined";
console.log(JSON.stringify(s.match(u)), s.search(u), [...s.matchAll(u)].length);
console.log(JSON.stringify(s.match(undefined)), s.search(undefined), [...s.matchAll(undefined)].length);
const t: any = new String("undefined!");
console.log(JSON.stringify(t.match(u)), t.search(u), [...t.matchAll(u)].length);
// a null pattern is ToString'd: "null"
console.log(JSON.stringify(s.match(null)), s.search(null));
