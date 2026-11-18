// `String.prototype.match` replaced: the call runs the user's method.

const re = /a/;
const orig = String.prototype.match;
(String.prototype as any).match = function (this: string, r: RegExp): string[] {
  console.log("user match", this.length, r.source);
  return ["user"];
};

function run(s: string): void {
  const m = s.match(re);
  if (m !== null) {
    console.log(m[0], m.index);
  } else {
    console.log("miss");
  }
}

run("banana");
String.prototype.match = orig;
run("banana");
