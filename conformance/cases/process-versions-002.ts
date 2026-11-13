// process.versions through an alias of process reads the object's own
// member, the same object a direct read gets
const p: any = process;
console.log(typeof p.versions.node, p.versions === process.versions);
console.log(p.version === process.version, process.version.startsWith("v"));
