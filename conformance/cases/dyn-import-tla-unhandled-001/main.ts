// a module whose own evaluation rejects after its importer already
// failed has no reaction left: only the import() promises are tracked
// for rejection, and all of them are caught here
try {
  await import("./c.ts");
} catch (e) {
  console.log("c", e.message);
}
try {
  await import("./q.ts");
} catch (e) {
  console.log("q", e.message);
}
try {
  await import("./d.ts");
} catch (e) {
  console.log("d", e.message);
}
for (let i = 0; i < 10; i++) {
  await Promise.resolve();
}
console.log("end");
