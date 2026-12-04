// With a protocol write elsewhere in the program, an `any` pattern that
// is no object still takes step 4 of each String method: undefined is
// the empty pattern for match / matchAll / search (RegExpCreate), and
// split's separator is ToString'd before a zero limit answers [].
const o: any = {};
o.exec = () => null;
const u: any = undefined;
console.log(JSON.stringify("abc".match(u)), "abc".search(u), [..."ab".matchAll(u)].length);
const bad: any = {
  toString() {
    throw new Error("sep");
  },
};
try {
  console.log("foo".split(bad, 0));
} catch (e) {
  console.log("threw", (e as Error).message);
}
const sep: any = "o";
console.log("foo".split(sep, 0).length, "foo".split(u, 0).length, "foo".split(sep, 2));
console.log(JSON.stringify("a.c".match(".")), o.exec());
