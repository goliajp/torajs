// A regex whose own `exec` is replaced: @@match calls the user's exec,
// so the result is whatever it returns.

const re = /a/;
(re as any).exec = function (s: string): RegExpExecArray | null {
  console.log("user exec", s);
  return null;
};

function run(s: string): void {
  const m = s.match(re);
  if (m === null) {
    console.log("null from user exec");
  } else {
    console.log(m.index);
  }
}

run("banana");
