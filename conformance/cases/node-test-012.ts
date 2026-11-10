// normalize: test-durations
// node:test reached through a dynamic import resolves as the static
// import does: the namespace holds `test`, `describe` and the rest, and
// its default export is `test`; the expected output is Node's
const nt: any = await import("node:test");
console.log("namespace", typeof nt.test, typeof nt.describe, typeof nt.it, nt.default === nt.test, nt.it === nt.test);

nt.describe("dynamic suite", () => {
  nt.it("inside", () => console.log("inside ran"));
});

nt.test("dynamic test", async (t: any) => {
  await t.test("sub", () => console.log("sub ran"));
});
