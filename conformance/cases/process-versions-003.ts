// process.versions is an open dictionary: a key it may lack (`bun`,
// which tr does not answer, `v8`) compiles and reads a string or
// undefined, a key no runtime has reads undefined, and a write is kept
const bun = typeof process.versions.bun;
console.log(bun === "undefined" || bun === "string", typeof process.versions.no_such_key === "undefined");
const v8 = process.versions.v8;
console.log(v8 === undefined || typeof v8 === "string", Object.keys(process.versions).includes("node"));
process.versions.node = "x";
console.log(process.versions.node, process.versions["node"]);
