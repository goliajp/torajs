// process.exit(255) from a finally block: the largest status a
// process can report, and the finally body's output before it
//
// exit-code: 255
function f(): number {
  try {
    console.log("try");
    return 1;
  } finally {
    console.log("finally");
    process.exit(255);
  }
}
console.log(f());
