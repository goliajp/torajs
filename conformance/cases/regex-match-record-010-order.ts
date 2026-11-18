// The receiver is evaluated before the match runs, and once.

const re = /b/;
let calls = 0;

function subject(i: number): string {
  calls = calls + 1;
  console.log("subject", i);
  return i % 2 === 0 ? "abc" : "xyz";
}

function run(): void {
  for (let i = 0; i < 3; i = i + 1) {
    const m = subject(i).match(re);
    console.log("after", i, m === null ? "miss" : m.index);
  }
  console.log("calls", calls);
}

run();
