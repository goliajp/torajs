// a match result read only by position stays correct when the pattern has named groups or the d flag
const re = /(?<w>\w+)@(?<h>\w+)/;
function run(s: string): void {
  const m = s.match(re);
  if (m !== null) console.log(m.index, m[0], m[1], m[2], m[1].length, m.input);
  else console.log("miss");
}
function lit(s: string): void {
  const m = s.match(/(?<n>\d+)/);
  if (m) console.log(m.index, m[1]);
}
run("mail ab@cd");
run("none");
lit("x42");
