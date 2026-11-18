// An own `[Symbol.match]` on the regex object replaces the matcher.

const re = /a/;
(re as any)[Symbol.match] = function (s: string): string[] {
  console.log("own @@match", s);
  return ["own"];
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
