// `m.index` and group lengths count UTF-16 code units: astral
// characters before and inside the match count twice.

const re = /(é+)(\u{1F600}?)x/u;

function run(s: string): void {
  const m = s.match(re);
  if (m !== null) {
    console.log(m.index, m[0].length, m[1].length, m[2].length, m.input.length);
  } else {
    console.log("miss");
  }
}

run("abcéx");
run("😀😀éé😀x");
run("日本éx!");
run("x");
