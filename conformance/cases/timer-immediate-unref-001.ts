// an unreferenced immediate does not hold the process open on its own
const j = setImmediate(() => console.log("never: nothing else keeps the loop alive"));
j.unref();
console.log("sync", j.hasRef());
