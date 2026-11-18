// The regex arrives as a parameter or is built at run time: its flags
// are not known where the call is compiled, so the result is built as
// an array. A global regex answers every match and no index.

function run(s: string, re: RegExp): void {
  const m = s.match(re);
  if (m !== null) {
    console.log(m.length, m[0], m.index, m.input);
  } else {
    console.log("miss");
  }
}

run("a1b2", /\d/);
run("a1b2", /\d/g);
run("a1b2", new RegExp("[a-z]", process.argv.length > 99 ? "" : "g"));
run("xyz", /\d/);
