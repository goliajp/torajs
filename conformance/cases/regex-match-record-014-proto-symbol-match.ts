// `RegExp.prototype[Symbol.match]` replaced: every `s.match(re)` calls
// the user's method.

const re = /a/;
const orig = RegExp.prototype[Symbol.match];
RegExp.prototype[Symbol.match] = function (this: RegExp, s: string): RegExpMatchArray | null {
  console.log("user @@match", this.source, s);
  return null;
};

function run(s: string): void {
  const m = s.match(re);
  console.log(m === null ? "null" : m.index);
}

run("banana");
RegExp.prototype[Symbol.match] = orig;
run("banana");
