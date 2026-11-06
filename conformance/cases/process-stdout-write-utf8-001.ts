// process.stdout.write / stderr.write write the string as UTF-8,
// whatever its internal encoding
process.stdout.write("✔ ok\n");
process.stdout.write("plain\n");
process.stdout.write("café ÿ\n");
process.stdout.write("pair \u{1F600} end\n");
process.stdout.write("lone \uD800 high\n");
process.stdout.write("lone \uDC00 low\n");
const n = process.argv.length;
const built = "x".repeat(n) + "é" + "☃".repeat(2) + "\n";
process.stdout.write(built);
process.stdout.write("x".repeat(300) + "é".repeat(300) + "\n");
process.stderr.write("err ✔ café \u{1F600}\n");
process.stderr.write("err plain\n");
console.log("after ✔");
