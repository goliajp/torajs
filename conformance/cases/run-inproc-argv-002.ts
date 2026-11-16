// process.argv[1] is the script's real path, as bun gives it: absolute
// and naming the file, whichever way tr runs the program, never the
// temp executable a spawned run starts (a built binary's own path,
// which also names the file, stands in for it)
const script = process.argv[1];
console.log(script.startsWith("/") || script.substring(1, 2) === ":");
console.log(script.includes("run-inproc-argv-002"));
console.log(script.includes("torajs-run-new-"), script.includes("/./") || script.includes("\\.\\"));
