// A bytes module named only by an import() that never runs: the
// program runs as if it were absent.
async function never(): Promise<any> {
  return await import("./f.bin", { with: { type: "bytes" } });
}
console.log(typeof never);
