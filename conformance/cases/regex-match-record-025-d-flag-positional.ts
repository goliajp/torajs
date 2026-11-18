// a match result read only by position stays correct when the pattern has named groups or the d flag
const re = /(a)(b)?/d;
function run(s: string): void {
  const m = s.match(re);
  if (m !== null) console.log(m.index, m[0], m[1], m[2], m.input);
  else console.log("miss");
}
function ind(s: string): void {
  const m = s.match(/(q)(r)?/d);
  if (m !== null) {
    console.log(m.index, JSON.stringify((m as any).indices));
  }
}
run("xab");
run("xa");
ind("zq");
