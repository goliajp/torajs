// an import() of a CommonJS file evaluates the file when the import()
// runs (§16.2.1.5.3 Evaluate from HostLoadImportedModule's
// continuation), so one that never runs never evaluates it: the
// file's body neither prints nor throws
console.log("main body");
if (process.argv.length > 99) {
  await import("./c.cjs");
}
console.log("main end");
