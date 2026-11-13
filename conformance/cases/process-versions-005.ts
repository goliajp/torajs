// a member named version on another object, beside the process object
// read for its stdout alone: the object carries no versions for it
const pkg = { version: "1.2.3", versions: [1, 2] };
console.log(pkg.version, pkg.versions.length, typeof process.platform);
const out = process.stdout;
out.write(pkg.version.startsWith("1") + "\n");
