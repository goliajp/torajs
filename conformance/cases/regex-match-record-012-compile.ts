// Annex B `compile` re-initialises the regex in place: after it adds
// `g`, `match` answers every match and the result has no index.

const re = /a/;

function run(s: string): void {
  const m = s.match(re);
  if (m !== null) {
    console.log(m.length, m.index, m[0]);
  } else {
    console.log("miss");
  }
}

run("banana");
re.compile("a", "g");
run("banana");
re.compile("n(a)");
run("banana");
