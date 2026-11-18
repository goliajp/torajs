// The receiver is a one-character view (`charAt`): the match runs on
// the character as a string.

function run(s: string): void {
  let hits = 0;
  for (let i = 0; i < s.length; i = i + 1) {
    const m = s.charAt(i).match(/[lw]/);
    if (m) {
      hits = hits + 1 + m.index + m.input.length;
      console.log(i, m[0], m.index, m.input);
    }
  }
  console.log(hits);
}

run("hello world");
