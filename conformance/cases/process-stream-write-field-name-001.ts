// A program object's own `stdout` / `stderr` fields, filled from array
// elements, leave `process.stdout.write` / `process.stderr.write`
// resolving as the host streams.
class Streams {
  stdout: any = null;
  stderr: any = null;
}

function fill(got: string[]): Streams {
  const s = new Streams();
  s.stdout = got[0];
  s.stderr = got[1];
  return s;
}

const s = fill(["out", "err"]);
console.log(s.stdout, s.stderr);
const literal = { stdout: ["x", "y"][0], stderr: ["x", "y"][1] };
console.log(literal.stdout, literal.stderr);
process.stdout.write("through process.stdout\n");
process.stderr.write("");
console.log("done");
