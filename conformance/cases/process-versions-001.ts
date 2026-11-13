// process.version / process.versions read straight off process, and the
// optional-chain probe packages use to pick a Node path
const node = typeof process === "object" && process.versions?.node !== undefined;
console.log(node, typeof process.versions, typeof process.versions.node);
console.log(/^v\d+\.\d+\.\d+$/.test(process.version), process.version === "v" + process.versions.node);
const v = process.versions;
console.log(v === process.versions);
