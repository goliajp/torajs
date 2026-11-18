// A group that did not participate reads as `undefined`, and measuring
// it throws the TypeError `undefined.length` throws.

const re = /(a)|(b)/;

function run(s: string): void {
  const m = s.match(re);
  if (m === null) {
    console.log(s, "miss");
    return;
  }
  console.log(s, m.index, m[0], m[1], m[2], typeof m[2]);
  try {
    console.log(m[1].length + m[2].length);
  } catch (e) {
    console.log("length of a missing group throws", e instanceof TypeError);
  }
}

run("xa");
run("xb");
run("xc");
